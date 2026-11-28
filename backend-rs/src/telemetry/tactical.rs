//! Star Citizen 4.x Tactical Calculators, ASOP Claims, Quantanium Timer & Klescher Parole Math.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

fn now_epoch() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

#[derive(Clone, Copy)]
struct AstroNode {
    key: &'static str,
    name: &'static str,
    system: &'static str,
    holo_key: &'static str,
    x_gm: f64,
    z_gm: f64,
    aliases: &'static [&'static str],
}

const ASTRO_NODES: &[AstroNode] = &[
    AstroNode {
        key: "hurston",
        name: "Hurston (Lorville / Everus)",
        system: "Stanton",
        holo_key: "Hurston",
        x_gm: 12.85,
        z_gm: 0.0,
        aliases: &["lorville", "everus", "everus harbor", "arial", "aberdeen", "magda", "ita", "hur-l1", "hur-l2"],
    },
    AstroNode {
        key: "crusader",
        name: "Crusader (Orison / Seraphim)",
        system: "Stanton",
        holo_key: "Crusader",
        x_gm: -15.10,
        z_gm: 11.60,
        aliases: &["orison", "seraphim", "yela", "grim hex", "grimhex", "daymar", "cellin", "cru-l1"],
    },
    AstroNode {
        key: "arccorp",
        name: "ArcCorp (Area18 / Baijini)",
        system: "Stanton",
        holo_key: "ArcCorp",
        x_gm: -18.40,
        z_gm: -22.10,
        aliases: &["area18", "area 18", "baijini", "baijini point", "lyria", "wala", "arc-l1"],
    },
    AstroNode {
        key: "microtech",
        name: "MicroTech (New Babbage / Tressler)",
        system: "Stanton",
        holo_key: "MicroTech",
        x_gm: 22.40,
        z_gm: 37.10,
        aliases: &["new babbage", "babbage", "tressler", "port tressler", "calliope", "clio", "euterpe", "mic-l1"],
    },
    AstroNode {
        key: "stanton_pyro_gate",
        name: "Stanton-Pyro Jump Gateway",
        system: "Stanton",
        holo_key: "Pyro Gateway",
        x_gm: 16.50,
        z_gm: -18.20,
        aliases: &["pyro gateway", "stanton pyro gate", "pyro jump point", "stanton gateway"],
    },
    AstroNode {
        key: "pyro_stanton_gate",
        name: "Pyro-Stanton Jump Gateway",
        system: "Pyro",
        holo_key: "Stanton Gateway",
        x_gm: -24.00,
        z_gm: 18.00,
        aliases: &["pyro stanton gate", "stanton jump point"],
    },
    AstroNode {
        key: "pyro1",
        name: "Pyro I",
        system: "Pyro",
        holo_key: "Pyro I",
        x_gm: -6.20,
        z_gm: 3.80,
        aliases: &["pyro 1", "pyro i"],
    },
    AstroNode {
        key: "monox",
        name: "Monox / Checkmate (Pyro II)",
        system: "Pyro",
        holo_key: "Monox",
        x_gm: 11.40,
        z_gm: 7.90,
        aliases: &["pyro ii", "pyro 2", "checkmate", "checkmate station"],
    },
    AstroNode {
        key: "bloom",
        name: "Bloom / Orbituary (Pyro III)",
        system: "Pyro",
        holo_key: "Bloom",
        x_gm: 19.80,
        z_gm: -14.60,
        aliases: &["pyro iii", "pyro 3", "orbituary", "orbituary station", "pyro"],
    },
    AstroNode {
        key: "pyro5",
        name: "Pyro V & Moons (Patch City)",
        system: "Pyro",
        holo_key: "Pyro V",
        x_gm: -34.50,
        z_gm: -26.80,
        aliases: &["pyro 5", "pyro v", "pyro iv", "pyro 4", "ignis", "vatra", "adir", "fairo", "fuego", "vuur", "patch city"],
    },
    AstroNode {
        key: "terminus",
        name: "Terminus / Ruin Station (Pyro VI)",
        system: "Pyro",
        holo_key: "Terminus",
        x_gm: 48.20,
        z_gm: -41.50,
        aliases: &["pyro vi", "pyro 6", "ruin", "ruin station"],
    },
    AstroNode {
        key: "pyro_nyx_gate",
        name: "Pyro-Nyx Jump Gateway",
        system: "Pyro",
        holo_key: "Nyx Gateway",
        x_gm: -42.00,
        z_gm: 31.00,
        aliases: &["nyx gateway", "nyx jump point"],
    },
    AstroNode {
        key: "nyx_pyro_gate",
        name: "Nyx-Pyro Jump Gateway",
        system: "Nyx",
        holo_key: "Pyro Gateway",
        x_gm: -14.00,
        z_gm: 9.50,
        aliases: &["nyx gate"],
    },
    AstroNode {
        key: "glaciem",
        name: "Glaciem Asteroid Ring (Nyx)",
        system: "Nyx",
        holo_key: "Glaciem Ring",
        x_gm: 6.80,
        z_gm: -4.50,
        aliases: &["glaciem ring", "nyx belt"],
    },
    AstroNode {
        key: "delamar",
        name: "Delamar / Levski (Nyx)",
        system: "Nyx",
        holo_key: "Delamar",
        x_gm: 16.20,
        z_gm: -11.80,
        aliases: &["levski", "nyx"],
    },
];

fn resolve_astro_node(query: &str, default_key: &str) -> &'static AstroNode {
    let q = query.trim().to_lowercase();
    if !q.is_empty() {
        for n in ASTRO_NODES {
            if q == n.key
                || q == n.holo_key.to_lowercase()
                || q == n.name.to_lowercase()
                || n.aliases.iter().any(|&a| q == a)
            {
                return n;
            }
        }
        for n in ASTRO_NODES {
            if n.name.to_lowercase().contains(&q)
                || n.aliases.iter().any(|&a| a.contains(&q) || q.contains(a))
            {
                return n;
            }
        }
    }
    ASTRO_NODES
        .iter()
        .find(|n| n.key == default_key)
        .unwrap_or(&ASTRO_NODES[1])
}

fn node_by_key(key: &str) -> &'static AstroNode {
    ASTRO_NODES.iter().find(|n| n.key == key).unwrap_or(&ASTRO_NODES[0])
}

fn dist_gm(a: &AstroNode, b: &AstroNode) -> f64 {
    let d = (a.x_gm - b.x_gm).hypot(a.z_gm - b.z_gm);
    (d * 100.0).round() / 100.0
}

pub fn plan_quantum_route(
    origin: &str,
    destination: &str,
    drive_size: &str,
    quantum_fuel_pct: f64,
) -> Value {
    let orig = resolve_astro_node(origin, "crusader");
    let dest = resolve_astro_node(destination, "bloom");

    let d_norm = drive_size.trim().to_uppercase();
    let dsize = match d_norm.as_str() {
        "1" | "SIZE 1" | "SMALL" | "S1" => "S1",
        "3" | "SIZE 3" | "LARGE" | "CAPITAL" | "S3" => "S3",
        _ => "S2",
    };
    let (speed_gm_s, max_range_gm, spool_s, drive_label) = match dsize {
        "S1" => (0.165, 46.0, 6.0, "Size 1 Quantum Drive (Fighter / Small — ~46 Gm range)"),
        "S3" => (0.245, 280.0, 9.5, "Size 3 Quantum Drive (Large / Capital / Galaxy / C2 — ~280 Gm range)"),
        _ => (0.198, 105.0, 7.5, "Size 2 Quantum Drive (Medium / Zeus / Cutlass / MOLE — ~105 Gm range)"),
    };
    let cur_fuel = quantum_fuel_pct.clamp(0.0, 100.0);

    let mut legs: Vec<Value> = Vec::new();
    let mut waypoints: Vec<String> = vec![orig.name.to_string()];

    let add_qt = |a: &AstroNode, b: &AstroNode, legs: &mut Vec<Value>, waypoints: &mut Vec<String>| {
        if a.key == b.key {
            return;
        }
        let d = dist_gm(a, b).max(0.8);
        let sec = ((spool_s + (d / speed_gm_s) + 8.0) * 10.0).round() / 10.0;
        let fp = ((d / max_range_gm) * 100.0 * 10.0).round() / 10.0;
        legs.push(json!({
            "kind": "QUANTUM",
            "system": a.system,
            "from": a.name,
            "to": b.name,
            "from_holo": a.holo_key,
            "to_holo": b.holo_key,
            "distance_gm": d,
            "duration_sec": sec,
            "fuel_pct": fp,
        }));
        waypoints.push(b.name.to_string());
    };
    let add_gate = |fg: &AstroNode, tg: &AstroNode, legs: &mut Vec<Value>, waypoints: &mut Vec<String>| {
        legs.push(json!({
            "kind": "JUMP_POINT",
            "system": format!("{}->{}", fg.system, tg.system),
            "from": fg.name,
            "to": tg.name,
            "from_holo": fg.holo_key,
            "to_holo": tg.holo_key,
            "distance_gm": 0.0,
            "duration_sec": 85.0,
            "fuel_pct": 2.5,
        }));
        waypoints.push(format!("[JUMP TUNNEL -> {}]", tg.system.to_uppercase()));
    };

    if orig.system == dest.system {
        add_qt(orig, dest, &mut legs, &mut waypoints);
    } else if orig.system == "Stanton" && dest.system == "Pyro" {
        let sp = node_by_key("stanton_pyro_gate");
        let ps = node_by_key("pyro_stanton_gate");
        add_qt(orig, sp, &mut legs, &mut waypoints);
        add_gate(sp, ps, &mut legs, &mut waypoints);
        add_qt(ps, dest, &mut legs, &mut waypoints);
    } else if orig.system == "Pyro" && dest.system == "Stanton" {
        let ps = node_by_key("pyro_stanton_gate");
        let sp = node_by_key("stanton_pyro_gate");
        add_qt(orig, ps, &mut legs, &mut waypoints);
        add_gate(ps, sp, &mut legs, &mut waypoints);
        add_qt(sp, dest, &mut legs, &mut waypoints);
    } else if orig.system == "Pyro" && dest.system == "Nyx" {
        let pn = node_by_key("pyro_nyx_gate");
        let np = node_by_key("nyx_pyro_gate");
        add_qt(orig, pn, &mut legs, &mut waypoints);
        add_gate(pn, np, &mut legs, &mut waypoints);
        add_qt(np, dest, &mut legs, &mut waypoints);
    } else if orig.system == "Nyx" && dest.system == "Pyro" {
        let np = node_by_key("nyx_pyro_gate");
        let pn = node_by_key("pyro_nyx_gate");
        add_qt(orig, np, &mut legs, &mut waypoints);
        add_gate(np, pn, &mut legs, &mut waypoints);
        add_qt(pn, dest, &mut legs, &mut waypoints);
    } else if orig.system == "Stanton" && dest.system == "Nyx" {
        let sp = node_by_key("stanton_pyro_gate");
        let ps = node_by_key("pyro_stanton_gate");
        let pn = node_by_key("pyro_nyx_gate");
        let np = node_by_key("nyx_pyro_gate");
        add_qt(orig, sp, &mut legs, &mut waypoints);
        add_gate(sp, ps, &mut legs, &mut waypoints);
        add_qt(ps, pn, &mut legs, &mut waypoints);
        add_gate(pn, np, &mut legs, &mut waypoints);
        add_qt(np, dest, &mut legs, &mut waypoints);
    } else {
        let np = node_by_key("nyx_pyro_gate");
        let pn = node_by_key("pyro_nyx_gate");
        let ps = node_by_key("pyro_stanton_gate");
        let sp = node_by_key("stanton_pyro_gate");
        add_qt(orig, np, &mut legs, &mut waypoints);
        add_gate(np, pn, &mut legs, &mut waypoints);
        add_qt(pn, ps, &mut legs, &mut waypoints);
        add_gate(ps, sp, &mut legs, &mut waypoints);
        add_qt(sp, dest, &mut legs, &mut waypoints);
    }

    let total_gm = (legs.iter().map(|l| l["distance_gm"].as_f64().unwrap_or(0.0)).sum::<f64>() * 100.0).round() / 100.0;
    let total_sec = legs.iter().map(|l| l["duration_sec"].as_f64().unwrap_or(0.0)).sum::<f64>().round() as u64;
    let fuel_req_pct = (legs.iter().map(|l| l["fuel_pct"].as_f64().unwrap_or(0.0)).sum::<f64>() * 10.0).round() / 10.0;
    let mins = total_sec / 60;
    let secs = total_sec % 60;
    let eta_label = if mins > 0 { format!("{mins}m {secs:02}s") } else { format!("{secs}s") };

    let can_nonstop = fuel_req_pct <= cur_fuel;
    let via_jump = orig.system != dest.system;
    let refuel_warning: Value = if !can_nonstop {
        if dest.system == "Pyro" || orig.system == "Pyro" {
            json!(format!(
                "INSUFFICIENT QUANTUM FUEL ({cur_fuel:.0}% available vs {fuel_req_pct:.0}% required). Top off at Stanton-Pyro Gateway or Checkmate Station before crossing deep Pyro!"
            ))
        } else {
            json!(format!(
                "INSUFFICIENT QUANTUM FUEL ({cur_fuel:.0}% available vs {fuel_req_pct:.0}% required). Stop at a Lagrange R&R station to refuel mid-route."
            ))
        }
    } else {
        Value::Null
    };

    let target_sys = dest.system;
    let qt_in_dest: Vec<&Value> = legs
        .iter()
        .filter(|l| l["kind"] == "QUANTUM" && l["system"] == target_sys)
        .collect();
    let (holo_from, holo_to) = if !qt_in_dest.is_empty() {
        (
            qt_in_dest[0]["from_holo"].as_str().unwrap_or(orig.holo_key),
            qt_in_dest[qt_in_dest.len() - 1]["to_holo"].as_str().unwrap_or(dest.holo_key),
        )
    } else {
        (orig.holo_key, dest.holo_key)
    };

    json!({
        "origin": orig.name,
        "origin_system": orig.system,
        "from_system": orig.system,
        "destination": dest.name,
        "destination_system": dest.system,
        "to_system": dest.system,
        "drive_size": dsize,
        "drive_label": drive_label,
        "via_jump_point": via_jump,
        "total_distance_gm": total_gm,
        "distance_gm": total_gm,
        "estimated_seconds": total_sec,
        "eta_label": eta_label,
        "fuel_required_pct": fuel_req_pct,
        "fuel_needed_pct": fuel_req_pct,
        "current_fuel_pct": cur_fuel,
        "can_complete_nonstop": can_nonstop,
        "fuel_ok": can_nonstop,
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
        "summary": if via_jump {
            format!("Cross-system jump {} -> {} via Jump Point Gateway (~{total_gm:.1} Gm, ETA {eta_label}). Fuel check: {}.", orig.system, dest.system, if can_nonstop { "GREEN" } else { "REFUEL AT GATEWAY" })
        } else {
            format!("Intra-system Quantum route in {target_sys}: {} -> {} (~{total_gm:.1} Gm, ETA {eta_label}).", orig.name, dest.name)
        },
    })
}

pub fn estimate_qt_travel_minutes(origin: &str, destination: &str, drive_size: &str) -> f64 {
    let o_trim = origin.trim();
    let d_trim = destination.trim();
    if o_trim.is_empty() || d_trim.is_empty() || o_trim.eq_ignore_ascii_case(d_trim) {
        return 1.8;
    }
    let orig = resolve_astro_node(o_trim, "crusader");
    let dest = resolve_astro_node(d_trim, "crusader");
    if orig.key == dest.key {
        return 1.8;
    }
    let route = plan_quantum_route(o_trim, d_trim, drive_size, 100.0);
    let sec = route["estimated_seconds"].as_f64().unwrap_or(180.0);
    (sec / 60.0).max(1.8)
}

pub fn analyze_mining_rock(
    ore_name: &str,
    mass: f64,
    resistance_pct: f64,
    instability: f64,
    composition_pct: f64,
    ship_type: &str,
) -> Value {
    let ore_clean = ore_name.trim();
    let (auec_per_scu, is_volatile, tier_note) = match ore_clean.to_lowercase().as_str() {
        "quantanium" => (27_800.0, true, "Tier-S Volatile (15:00 timer once extracted!)"),
        "bexalite" => (17_400.0, false, "Tier-A High-Value Non-Volatile"),
        "taranite" => (16_900.0, false, "Tier-A High-Value Non-Volatile"),
        "gold" => (8_450.0, false, "Tier-B Precious Metal"),
        "borase" => (7_800.0, false, "Tier-B Industrial Ore"),
        "laranite" => (7_400.0, false, "Tier-B Industrial Ore"),
        "agricium" => (6_900.0, false, "Tier-B Industrial Ore"),
        "beryl" => (4_650.0, false, "Tier-C Reliable Bulk Ore"),
        "hephaestanite" => (4_200.0, false, "Tier-C Industrial Ore"),
        "titanium" => (2_450.0, false, "Tier-D Common Structural"),
        "tungsten" => (2_100.0, false, "Tier-D Common Heavy"),
        "quartz" => (1_550.0, false, "Tier-D Common Silicate"),
        "iron" => (1_150.0, false, "Tier-D Base Metal"),
        _ => (6_500.0, false, "Standard Mineable"),
    };

    let clamped_mass = mass.max(100.0);
    let clamped_res = resistance_pct.clamp(0.0, 92.0);
    let clamped_instab = instability.max(0.0);
    let clamped_comp = composition_pct.clamp(1.0, 100.0);

    let raw_eff_mass = clamped_mass / (1.0 - (clamped_res / 100.0)).max(0.08);
    let sabir_res = clamped_res * 0.50;
    let sabir_eff_mass = clamped_mass / (1.0 - (sabir_res / 100.0)).max(0.08);
    let is_mole = ship_type.to_lowercase().contains("mole");

    let (verdict, recommended_setup, can_solo_prospector, can_mole) = if raw_eff_mass <= 5_400.0 {
        ("SOLO_PROSPECTOR_EASY", "Stock Arbor MH1 or Hofstede-S1 — clean solo crack.", true, true)
    } else if raw_eff_mass <= 9_600.0 {
        ("SOLO_PROSPECTOR_HELIX", "Helix I (S1) + Rieger-C3 passive module.", true, true)
    } else if sabir_eff_mass <= 11_800.0 {
        ("SOLO_WITH_GADGET", "Attach a Sabir (-50% Resistance) or BoreMax gadget to the rock + Helix I + Surge module.", true, true)
    } else if sabir_eff_mass <= 26_000.0 {
        ("REQUIRES_MOLE_OR_2_SHIPS", "Too dense for a solo S1 Prospector — bring an ARGO MOLE (S2 Helix II + Sabir gadget) or dual Prospectors.", false, true)
    } else {
        ("MULTI_CREW_MOLE_MAX", "Massive boulder — requires 2-3 coordinated S2 Helix II lasers on an ARGO MOLE + Sabir gadget + Surge.", false, sabir_eff_mass <= 42_000.0)
    };

    let instab_tip = if clamped_instab >= 7.5 {
        "High instability (>7.5): pair with BoreMax or Optimum module so the charge window doesn't spike into red overcharge!"
    } else {
        "Manageable instability — feather laser throttle at 85% as fracture sensor enters the green band."
    };

    let pure_raw_scu = ((clamped_mass * 0.02) * (clamped_comp / 100.0) * 10.0).round() / 10.0;
    let refined_scu = ((pure_raw_scu * 0.95) * 10.0).round() / 10.0;
    let est_payout = (refined_scu * auec_per_scu).round() as i64;
    let can_crack = if is_mole { can_mole } else { can_solo_prospector };

    json!({
        "ore_name": ore_clean,
        "tier_note": tier_note,
        "volatile_15m": is_volatile,
        "mass": clamped_mass.round(),
        "resistance_pct": (clamped_res * 10.0).round() / 10.0,
        "instability": (clamped_instab * 10.0).round() / 10.0,
        "composition_pct": (clamped_comp * 10.0).round() / 10.0,
        "effective_mass_raw": raw_eff_mass.round(),
        "effective_mass": raw_eff_mass.round(),
        "effective_mass_with_sabir": sabir_eff_mass.round(),
        "sabir_effective_mass": sabir_eff_mass.round(),
        "ship_evaluated": if is_mole { "ARGO MOLE" } else { "MISC Prospector" },
        "verdict": verdict,
        "can_crack_current_ship": can_crack,
        "can_solo_prospector": can_solo_prospector,
        "can_mole": can_mole,
        "recommended_setup": recommended_setup,
        "instability_advice": instab_tip,
        "estimated_pure_scu": refined_scu,
        "estimated_refined_scu": refined_scu,
        "estimated_payout_auec": est_payout,
        "estimated_value_auec": est_payout,
        "refinery_recommendation": "Dinyx Solventation (95% max yield, slowest) or Ferron Exchange (high yield, medium speed).",
    })
}

pub fn analyze_combat_threat(enemy_ship: &str, own_ship: &str) -> Value {
    let low = enemy_ship.to_lowercase();
    let own_low = own_ship.to_lowercase();

    let (name, role, agi, shields, threat, blindspot, tactic) = if low.contains("polaris") || low.contains("idris") {
        (
            "Aegis Polaris / Frigate",
            "Capital Torpedo Corvette / Frigate",
            1,
            "Capital S4 Quadrant Shields + PDCs",
            "Size 10 Capital Torpedoes + automated Point Defense Cannons.",
            "Slow hull rotation; ventral aft engineering blindspot.",
            "Unless flying a coordinated bombing wing, switch to NAV immediately, pop Noise, and Quantum out!",
        )
    } else if low.contains("hammerhead") {
        (
            "Aegis Hammerhead",
            "Anti-Fighter Corvette",
            2,
            "2x S3 Quadrant Shields",
            "6x quad-S4 manned turrets — 24 guns shred light fighters inside 1.5 km!",
            "Small nose/tail deadzones; vulnerable to S5+ cannons outside 2.0 km.",
            "Do NOT brawl a crewed Hammerhead in a solo fighter; kite at max ballistic range or disengage.",
        )
    } else if low.contains("corsair") {
        (
            "Drake Corsair",
            "Heavy Gunship Explorer",
            3,
            "1x S3 Quadrant Shield",
            "Devastating pilot nose firepower (4x S5 + 2x S4) — melts anything in front of it!",
            "Slow pitch/roll & fragile asymmetric wings; weak rear-ventral coverage.",
            "NEVER sit in front of a Corsair's nose! Orbit tight behind its engines or shoot off its starboard wing.",
        )
    } else if low.contains("constellation") || low.contains("connie") {
        (
            "RSI Constellation Andromeda",
            "Heavy Multi-Crew Gunship",
            3,
            "1x S3 Quadrant Shield + 52x Missiles",
            "4x S5 pilot guns + huge missile racks.",
            "Slow turn rate; vulnerable tail & engine nacelles.",
            "Pop decoy bursts (H) early against missile spam and corkscrew into its rear 6 o'clock.",
        )
    } else if low.contains("f7a") || low.contains("hornet") {
        (
            "Anvil F7A Hornet Mk II",
            "Medium Superiority Fighter",
            7,
            "2x S1 Shields + Heavy Armor",
            "Brutal 6-gun alpha DPS (S4 + S3 mounts); shreds medium hulls in head-on passes.",
            "Lower yaw/strafe authority than Gladius; rear-ventral pancake profile is wide.",
            "Never trade nose-to-nose! Offset 30 degrees off-bore, push into its rear dorsal arc, or kite beyond 1.4 km.",
        )
    } else if low.contains("f8") || low.contains("lightning") {
        (
            "Anvil F8C Lightning",
            "Heavy Fighter",
            5,
            "2x S2 Shields",
            "8-gun heavy brawler with massive shield pool.",
            "Sluggish pitch/roll recovery in close-knife fights.",
            "Hug <450m in its dorsal blindspot or focus a single S2 shield face / jump out.",
        )
    } else if low.contains("gladius") || low.contains("arrow") {
        (
            if low.contains("arrow") { "Anvil Arrow" } else { "Aegis Gladius" },
            "Light Fighter",
            9,
            "1-2x S1 Bubble Shields",
            "High SCM pitch/jerk rate; deadly nose-on with 3x S3 repeaters.",
            "Fragile side profile & thin shield pool when boost-depleted.",
            "Avoid prolonged flat rate-fights in heavier ships; force back-strafe decoupled passes and focus shields.",
        )
    } else if low.contains("eclipse") || low.contains("retaliator") {
        (
            "Aegis Eclipse / Retaliator",
            "Stealth S9 Torpedo Bomber",
            6,
            "Stealth S1 / Heavy S2",
            "Fires lethal Size 9 Torpedoes capable of one-shotting medium/large ships!",
            "Weak sustained gun DPS once torpedoes are spoofed.",
            "IMMEDIATELY dump a 3-4 Decoy burst (H) + Noise (J) and strafe 90 degrees orthogonal to the torpedo vector!",
        )
    } else if low.contains("cutlass") || low.contains("cutty") {
        (
            "Drake Cutlass Black / Blue",
            "Medium Multi-Role / Interdictor",
            5,
            "1x S2 Shield",
            "4x pilot S3s + 2x S3 dorsal turret; Cutlass Blue carries a Quantum Dampener (QED)!",
            "Fragile forward VTOL engine nacelles — losing one cripples its torque!",
            "Sub-target its front/rear engine nacelles; if it's a Cutlass Blue flashing QED, burn past 2.2 km in NAV.",
        )
    } else {
        (
            enemy_ship,
            "Combat Vessel",
            5,
            "Balanced S1/S2 Shields",
            "Balanced SCM weapons & missiles.",
            "Rear engine thruster arc during boost turns.",
            "Keep shields focused forward on merge, equalize faces if tapped, and maintain 600-900m orbital strafe.",
        )
    };

    let own_agi = if own_low.contains("arrow") || own_low.contains("gladius") {
        9
    } else if own_low.contains("hornet") || own_low.contains("sabre") {
        7
    } else if own_low.contains("galaxy") || own_low.contains("c2") || own_low.contains("polaris") {
        2
    } else {
        4
    };
    let delta = own_agi - agi;
    let verdict = if role.contains("Torpedo") || role.contains("Capital") {
        "EVADE_TORPEDOES_OR_NAV_OUT"
    } else if own_agi <= 3 && agi >= 6 {
        "TURRET_KITE_OR_DISENGAGE_NAV"
    } else if delta >= 2 {
        "CLOSE_ORBIT_BLINDSPOT"
    } else if delta <= -2 {
        "DECOUPLED_BACKSTRAFE_NO_TURNFIGHT"
    } else {
        "BALANCED_SCM_DUEL"
    };

    json!({
        "enemy_ship": name,
        "enemy_role": role,
        "enemy_shields": shields,
        "enemy_threat": threat,
        "enemy_blindspot": blindspot,
        "own_ship": own_ship,
        "agility_comparison": format!("{own_ship} ({own_agi}/10) vs {name} ({agi}/10)"),
        "verdict": verdict,
        "tactical_callout": tactic,
    })
}

pub fn calculate_klescher_parole(sentence_hours: f64, sentence_minutes: f64, current_merits: i64) -> Value {
    let total_secs = ((sentence_hours * 3600.0) + (sentence_minutes * 60.0)).max(0.0).round() as i64;
    let have = current_merits.max(0);
    let merits_needed = (total_secs - have).max(0);
    let hadanite_gems = if merits_needed > 0 { ((merits_needed as f64) / 620.0).ceil() as i64 } else { 0 };
    let aphorite_gems = if merits_needed > 0 { ((merits_needed as f64) / 290.0).ceil() as i64 } else { 0 };
    let dolivine_gems = if merits_needed > 0 { ((merits_needed as f64) / 150.0).ceil() as i64 } else { 0 };
    let o2_missions = if merits_needed > 0 { ((merits_needed as f64) / 10_000.0).ceil() as i64 } else { 0 };
    let hrs = merits_needed / 3600;
    let mins = (merits_needed % 3600) / 60;
    let label = if hrs > 0 { format!("{hrs}h {mins:02}m") } else { format!("{mins}m") };

    json!({
        "sentence_seconds": total_secs,
        "current_merits": have,
        "merits_needed": merits_needed,
        "remaining_sentence_label": label,
        "hadanite_gems": hadanite_gems,
        "aphorite_gems": aphorite_gems,
        "dolivine_gems": dolivine_gems,
        "o2_kiosk_missions": o2_missions,
        "o2_kiosk_repairs": o2_missions,
        "summary": format!("Need {merits_needed} merits ({label}): ~{hadanite_gems} Hadanite gems or {o2_missions} Depth 8-12 O2 Kiosk repair contract(s)."),
    })
}

pub fn calculate_crew_payout_split(
    gross_revenue_auec: i64,
    upfront_cost_auec: i64,
    crew_handles: &[String],
    captain_handle: &str,
    captain_hull_bonus_pct: f64,
) -> Value {
    let net_profit = gross_revenue_auec - upfront_cost_auec;
    if net_profit <= 0 {
        return json!({
            "profitable": false,
            "gross_revenue_auec": gross_revenue_auec,
            "upfront_cost_auec": upfront_cost_auec,
            "net_profit_auec": net_profit,
            "crew_count": 1 + crew_handles.len(),
            "transfers": [],
            "captain_keeps_total_auec": gross_revenue_auec,
            "summary": format!("Operation netted {net_profit} aUEC after {upfront_cost_auec} aUEC principal — no crew transfers due."),
        });
    }

    let mut seen: HashSet<String> = HashSet::new();
    let cap_clean = captain_handle.trim();
    seen.insert(cap_clean.to_lowercase());
    let mut crew: Vec<String> = Vec::new();
    for h in crew_handles {
        let hc = h.trim();
        if !hc.is_empty() && seen.insert(hc.to_lowercase()) {
            crew.push(hc.to_string());
        }
    }
    let headcount = 1 + crew.len();
    let bonus_frac = if crew.is_empty() { 0.0 } else { (captain_hull_bonus_pct / 100.0).clamp(0.0, 0.50) };
    let cap_bonus = (net_profit as f64 * bonus_frac).round() as i64;
    let pool = net_profit - cap_bonus;
    let equal_share = pool / (headcount as i64);

    let mut transfers = Vec::new();
    let mut total_wired = 0i64;
    for member in &crew {
        let net_wire = ((equal_share as f64) / 1.005).floor() as i64;
        let fee = ((net_wire as f64) * 0.005).ceil() as i64;
        let wallet_cost = net_wire + fee;
        total_wired += wallet_cost;
        transfers.push(json!({
            "handle": member,
            "gross_share_auec": equal_share,
            "motrader_send_amount_auec": net_wire,
            "motrader_fee_auec": fee,
            "total_wallet_deduction_auec": wallet_cost,
        }));
    }
    let captain_keeps = gross_revenue_auec - total_wired;
    let each_crew_net = transfers
        .first()
        .and_then(|t| t["motrader_send_amount_auec"].as_i64())
        .unwrap_or(net_profit);

    json!({
        "profitable": true,
        "gross_revenue_auec": gross_revenue_auec,
        "upfront_cost_auec": upfront_cost_auec,
        "net_profit_auec": net_profit,
        "crew_count": headcount,
        "headcount": headcount,
        "captain_handle": cap_clean,
        "captain_reimbursed_cost_auec": upfront_cost_auec,
        "captain_net_profit_auec": captain_keeps - upfront_cost_auec,
        "captain_keeps_total_auec": captain_keeps,
        "each_crew_net_auec": each_crew_net,
        "transfers": transfers,
        "summary": format!("Net profit {net_profit} aUEC split {headcount} ways (Mo.Trader 0.5% tax included). Captain retains {captain_keeps} aUEC including principal."),
    })
}

#[derive(Clone, Debug, Default)]
pub struct QuantaniumTimer {
    pub active: bool,
    pub expires_at: f64,
    pub scu: f64,
    pub fired_thresholds: HashSet<i64>,
    pub asop_claims: Vec<AsopClaim>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AsopClaim {
    pub id: String,
    pub ship_name: String,
    pub expedited: bool,
    pub expedite_fee_auec: i64,
    pub duration_sec: f64,
    pub started_at: f64,
    pub ready_at: f64,
    pub notified: bool,
}

fn lookup_asop_spec(ship_query: &str) -> (&'static str, f64, f64, i64) {
    let q = ship_query.trim().to_lowercase();
    if ["arrow", "gladius", "pisces", "c8r", "fury", "buccaneer", "100i"].iter().any(|k| q.contains(k)) {
        ("Light Fighter / Snub", 4.0, 1.0, 1_850)
    } else if ["f7a", "hornet", "sabre", "avenger", "titan", "300i", "325a", "syulen"].iter().any(|k| q.contains(k)) {
        ("Medium Fighter", 6.5, 1.6, 3_200)
    } else if ["cutlass", "prospector", "vulture", "freelancer", "c1", "spirit", "f8c"].iter().any(|k| q.contains(k)) {
        ("Cutlass / Industrial S2", 8.0, 2.0, 4_600)
    } else if ["corsair", "constellation", "connie", "andromeda", "taurus", "mole", "redeemer"].iter().any(|k| q.contains(k)) {
        ("Constellation / Corsair / MOLE", 14.5, 3.6, 11_400)
    } else if ["c2", "m2", "hercules", "caterpillar", "starfarer", "600i"].iter().any(|k| q.contains(k)) {
        ("C2 Hercules / Heavy Freighter", 19.0, 4.8, 16_800)
    } else if ["galaxy", "perseus", "carrack", "reclaimer", "hammerhead"].iter().any(|k| q.contains(k)) {
        ("RSI Galaxy / Perseus / Sub-Capital", 26.0, 6.5, 26_500)
    } else if ["polaris", "890", "idris", "hull c"].iter().any(|k| q.contains(k)) {
        ("Aegis Polaris / Capital Hull", 38.0, 9.5, 44_000)
    } else {
        ("Zeus Mk II / Heavy S3", 10.5, 2.6, 6_900)
    }
}

impl QuantaniumTimer {
    pub fn start(&mut self, duration_sec: f64, scu: f64) -> Value {
        self.active = true;
        self.expires_at = now_epoch() + duration_sec.max(10.0);
        self.scu = scu;
        self.fired_thresholds.clear();
        self.status_json()
    }

    pub fn stop(&mut self) -> Value {
        self.active = false;
        self.expires_at = 0.0;
        self.fired_thresholds.clear();
        self.status_json()
    }

    pub fn status_json(&self) -> Value {
        if !self.active {
            return json!({
                "active": false,
                "remaining_sec": 0.0,
                "formatted": "INACTIVE",
                "scu": 0.0,
            });
        }
        let rem = (self.expires_at - now_epoch()).max(0.0);
        let sec = rem.round() as u64;
        json!({
            "active": rem > 0.0,
            "remaining_sec": sec,
            "formatted": format!("{:02}:{:02}", sec / 60, sec % 60),
            "scu": self.scu,
        })
    }

    pub fn start_asop_claim(&mut self, ship_name: &str, expedited: bool, override_minutes: Option<f64>) -> Value {
        let (_label, stock_m, exp_m, fee) = lookup_asop_spec(ship_name);
        let mins = override_minutes.unwrap_or(if expedited { exp_m } else { stock_m }).max(0.0);
        let now = now_epoch();
        let id = format!("asop_{}", &Uuid::new_v4().simple().to_string()[..6]);
        let clean_name = if ship_name.trim().is_empty() { "Unknown Ship".to_string() } else { ship_name.trim().to_string() };
        self.asop_claims.push(AsopClaim {
            id,
            ship_name: clean_name,
            expedited,
            expedite_fee_auec: if expedited { fee } else { 0 },
            duration_sec: (mins * 600.0).round() / 10.0,
            started_at: now,
            ready_at: now + mins * 60.0,
            notified: false,
        });
        self.list_asop_claims().pop().unwrap_or_else(|| json!({}))
    }

    pub fn clear_asop_claims(&mut self) {
        self.asop_claims.clear();
    }

    pub fn list_asop_claims(&self) -> Vec<Value> {
        let now = now_epoch();
        self.asop_claims
            .iter()
            .map(|c| {
                let rem = (c.ready_at - now).max(0.0);
                let sec = rem as u64;
                json!({
                    "id": c.id,
                    "ship_name": c.ship_name,
                    "expedited": c.expedited,
                    "expedite_fee_auec": c.expedite_fee_auec,
                    "duration_sec": c.duration_sec,
                    "started_at": c.started_at,
                    "ready_at": c.ready_at,
                    "remaining_sec": (rem * 10.0).round() / 10.0,
                    "formatted": if rem <= 0.0 { "READY".to_string() } else { format!("{:02}:{:02}", sec / 60, sec % 60) },
                    "ready": rem <= 0.0,
                })
            })
            .collect()
    }

    pub fn poll_alerts(&mut self) -> Vec<Value> {
        let mut alerts = Vec::new();
        let now = now_epoch();
        if self.active {
            let rem = self.expires_at - now;
            let marks: &[(i64, &str, &str)] = &[
                (600, "INFO", "Ten minutes remaining on volatile Quantanium cargo — set course for the nearest Lagrange refinery."),
                (300, "CAUTION", "Five minutes left on Quantanium stability! Get landing clearance at the refinery pad soon."),
                (120, "CRITICAL", "Two minutes to Quantanium critical instability! Land and store your ship immediately!"),
                (60, "CRITICAL", "Sixty seconds until Quantanium cargo detonation! Store the ship at ASOP or jettison cargo NOW!"),
                (0, "CRITICAL", "Quantanium containment lost — cargo detonation imminent!"),
            ];
            for &(sec_mark, sev, msg) in marks {
                if rem <= sec_mark as f64 && !self.fired_thresholds.contains(&sec_mark) {
                    self.fired_thresholds.insert(sec_mark);
                    alerts.push(json!({
                        "event_id": format!("qtm_{}", &Uuid::new_v4().simple().to_string()[..8]),
                        "event_type": "QUANTANIUM_TIMER",
                        "severity": sev,
                        "summary": msg,
                        "timestamp": now,
                    }));
                }
            }
            if rem <= 0.0 {
                self.active = false;
            }
        }
        for c in &mut self.asop_claims {
            if !c.notified && now >= c.ready_at {
                c.notified = true;
                alerts.push(json!({
                    "event_id": format!("asop_{}", c.id),
                    "event_type": "ASOP_CLAIM_READY",
                    "severity": "INFO",
                    "summary": format!("ASOP Terminal Update: your {} insurance claim is complete and ready for hangar retrieval!", c.ship_name),
                    "timestamp": now,
                }));
            }
        }
        alerts
    }
}
