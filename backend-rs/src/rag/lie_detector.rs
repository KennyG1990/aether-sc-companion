//! Deterministic Ground-Truth Lie & Flip-Flop Detector (Anti-Hallucination Engine).

use once_cell::sync::Lazy;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct TruthCheckResult {
    pub lie_detected: bool,
    pub flipflop_detected: bool,
    pub directive: String,
    pub details: Vec<String>,
}

static KNOWN_SHIPS: &[&str] = &[
    "idris", "javelin", "kracken", "kraken", "polaris", "perseus", "galaxy", "carrack",
    "zeus", "cutlass black", "cutlass blue", "cutlass red", "cutlass", "corsair",
    "gladius", "sabre", "arrow", "hornet", "f7a", "f8c", "vanguard", "eclipse",
    "hammerhead", "c2 hercules", "m2 hercules", "hercules", "spirit", "mercury",
    "prospector", "mole", "vulture", "reclaimer", "caterpillar", "ironclad", "hull c",
    "constellation", "taurus", "andromeda", "avenger titan", "pisces", "raft", "freelancer",
];

static KNOWN_PLANETS: &[&str] = &[
    "crusader", "orison", "yela", "daymar", "cellin", "grim hex",
    "hurston", "lorville", "aberdeen", "arial", "ita", "magda",
    "arccorp", "area18", "lyria", "wala",
    "microtech", "new babbage", "calliope", "clio", "euterpe",
    "pyro", "bloom", "checkmate", "ruin station", "monolith", "nyx", "levski",
];

static FLYING_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)\b(?:i(?:'m|\s+am)\s+(?:flying|in|piloting|sitting\s+in)|we(?:'re|\s+are)\s+(?:flying|in))\s+(?:an?\s+|the\s+)?([a-z0-9][a-z0-9 \-]{1,30})").unwrap()
});

static LOCATION_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)\b(?:we(?:'re|\s+are)|i(?:'m|\s+am))\s+(?:at|in|over|near|orbiting)\s+([a-z0-9][a-z0-9 \-]{2,26})").unwrap()
});

pub fn evaluate_pilot_truth(
    utterance: &str,
    live_ship_name: &str,
    live_planet: &str,
    live_zone: &str,
    prior_preference: Option<&str>,
) -> TruthCheckResult {
    let mut res = TruthCheckResult::default();
    let low = utterance.to_lowercase();
    let ship_low = live_ship_name.to_lowercase();
    let loc_low = format!("{} {}", live_planet.to_lowercase(), live_zone.to_lowercase());

    // 1. Live Vessel Lie Check (only when an active/telemetry vessel is actually known)
    if !ship_low.is_empty() {
        if let Some(cap) = FLYING_RE.captures(&low) {
            let claimed = cap.get(1).map(|m| m.as_str()).unwrap_or("");
            for &known in KNOWN_SHIPS {
                if claimed.contains(known) && !ship_low.contains(known) {
                    res.lie_detected = true;
                    res.details.push(format!(
                        "PILOT LIE DETECTED (LIVE VESSEL): Pilot claimed '{}' but live sensors confirm '{}'.",
                        known, live_ship_name
                    ));
                    break;
                }
            }
        }
    }

    // 2. Live Location Lie Check (exempt terminal/economy price reports & hangar status remarks)
    let econ_or_hangar_report = [
        "tdd", "cbd", "admin", "kiosk", "terminal", "selling", "buying", "bought", "sold",
        "auec", "scu", "price", "trade", "trading", "log that", "outpost", "hangar",
    ]
    .iter()
    .any(|w| low.contains(w));
    if !econ_or_hangar_report {
        if let Some(cap) = LOCATION_RE.captures(&low) {
            let claimed = cap.get(1).map(|m| m.as_str()).unwrap_or("");
            for &known in KNOWN_PLANETS {
                if claimed.contains(known) && !loc_low.contains(known) {
                    res.lie_detected = true;
                    res.details.push(format!(
                        "PILOT LIE DETECTED (LIVE LOCATION): Pilot claimed '{}' but ship navigation confirms '{}' ({}).",
                        known, live_zone, live_planet
                    ));
                    break;
                }
            }
        }
    }

    // 3. Preference Flip-Flop Check
    if let Some(prev) = prior_preference {
        if (low.contains("favorite ship") || low.contains("my favorite")) && !prev.is_empty() {
            let prev_low = prev.to_lowercase();
            for &known in KNOWN_SHIPS {
                if low.contains(known) && !prev_low.contains(known) {
                    res.flipflop_detected = true;
                    res.details.push(format!(
                        "PREFERENCE FLIP-FLOP: Pilot previously stated '{}' and now claims '{}'.",
                        prev, known
                    ));
                    break;
                }
            }
        }
    }

    if !res.details.is_empty() {
        res.directive = res.details.join(" ");
    }
    res
}

pub fn telemetry_summary_line(ship: &Value) -> String {
    let zone = ship.get("zone").and_then(Value::as_str).unwrap_or("Unknown");
    let mode = ship.get("master_mode").and_then(Value::as_str).unwrap_or("SCM");
    let hull = ship.get("hull_pct").and_then(Value::as_f64).unwrap_or(100.0);
    let h2 = ship.get("hydrogen_fuel_pct").and_then(Value::as_f64).unwrap_or(100.0);
    format!("Zone={zone} | Mode={mode} | Hull={hull:.0}% | H2={h2:.0}%")
}
