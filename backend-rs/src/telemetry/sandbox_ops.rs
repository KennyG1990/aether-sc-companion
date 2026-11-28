//! Emergent Star Citizen Sandbox Operations (Fixer Contracts), Chained Cockpit Macros & Quantum Radio.

use crate::telemetry::actions::ActionExecutor;
use crate::telemetry::keybinds::ActionMapsProfile;
use crate::telemetry::simulator::TelemetrySimulator;
use rand::seq::SliceRandom;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

fn now_epoch() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FixerStage {
    pub target_token: String,
    pub label: String,
    pub completed: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FixerOperation {
    pub op_id: String,
    pub style: String,
    pub title: String,
    pub brief: String,
    pub crew_note: String,
    pub challenge_rule: String,
    pub stages: Vec<FixerStage>,
    pub current_stage_idx: usize,
    pub started_at: f64,
    pub deadline_at: f64,
    pub status: String,
    pub holo_route: Value,
}

struct FixerTemplate {
    style: &'static str,
    title: &'static str,
    brief: &'static str,
    stages: &'static [(&'static str, &'static str)],
    system: &'static str,
    from_node: &'static str,
    to_node: &'static str,
    distance_gm: f64,
    eta_label: &'static str,
    via_jump_point: bool,
    time_limit_min: u64,
    challenge_rule: &'static str,
}

const FIXER_TEMPLATES: &[FixerTemplate] = &[
    FixerTemplate {
        style: "smuggling",
        title: "Operation Black-Ice Blockade Run",
        brief: "Pick up sealed cryo-med canisters at Grim HEX, punch through the Stanton-Pyro Jump Gateway without dropping below 50% shields, and touch down at Bloom (Orbituary).",
        stages: &[
            ("grim", "Stage 1: Dock or skim Grim HEX (Yela Belt) to secure the manifest."),
            ("pyro", "Stage 2: Transit the Stanton-Pyro Jump Point Gateway."),
            ("bloom", "Stage 3: Deliver untouched cargo to Orbituary / Bloom in Pyro."),
        ],
        system: "Pyro",
        from_node: "Stanton Gateway",
        to_node: "Bloom",
        distance_gm: 98.0,
        eta_label: "10m 11s",
        via_jump_point: true,
        time_limit_min: 28,
        challenge_rule: "No Master Mode SCM drops within 10 km of Jump Gate security patrols.",
    },
    FixerTemplate {
        style: "combat_patrol",
        title: "Operation Nine-Tails Sweep",
        brief: "Conduct a live weapons-free sweep from Seraphim Station through Yela's asteroid belt to Daymar orbit, clearing any hostile contacts or player pirates.",
        stages: &[
            ("seraphim", "Stage 1: Rally weapons-hot at Seraphim Station (Crusader Orbit)."),
            ("yela", "Stage 2: Sweep Yela Asteroid Ring with active Radar Pings."),
            ("daymar", "Stage 3: Conclude combat patrol in Daymar low orbit."),
        ],
        system: "Stanton",
        from_node: "Crusader",
        to_node: "Hurston",
        distance_gm: 31.9,
        eta_label: "3m 12s",
        via_jump_point: false,
        time_limit_min: 22,
        challenge_rule: "Keep all four shield faces above 40% — equalize shields under fire.",
    },
    FixerTemplate {
        style: "dead_reckoning",
        title: "Operation Blind-Vector Dead Reckoning",
        brief: "Old-school spacer navigation drill: depart Hurston Everus Harbor, jump to Aberdeen, and execute a decoupled low-altitude canyon pass (<250m AGL) before returning to Lorville.",
        stages: &[
            ("everus", "Stage 1: Clear Everus Harbor armistice zone."),
            ("aberdeen", "Stage 2: Enter Aberdeen atmosphere and fly 60s decoupled low-pass."),
            ("lorville", "Stage 3: Hail Lorville ATC and set down clean."),
        ],
        system: "Stanton",
        from_node: "Hurston",
        to_node: "ArcCorp",
        distance_gm: 38.3,
        eta_label: "3m 45s",
        via_jump_point: false,
        time_limit_min: 20,
        challenge_rule: "Manual touchdown without autoland!",
    },
    FixerTemplate {
        style: "industrial_heist",
        title: "Operation Glaciem Deep-Core Claim",
        brief: "Push out to Nyx's Glaciem Asteroid Ring or Lyria's belt, crack high-purity ore or salvage panels, and haul back to Levski / Area18 before pirate scouts lock your wake.",
        stages: &[
            ("glaciem", "Stage 1: Drop into Glaciem Asteroid Ring (Nyx) and ping deposits."),
            ("delamar", "Stage 2: Extract payload and burn for Delamar / Levski freeport."),
        ],
        system: "Nyx",
        from_node: "Glaciem Ring",
        to_node: "Delamar",
        distance_gm: 11.9,
        eta_label: "1m 18s",
        via_jump_point: false,
        time_limit_min: 30,
        challenge_rule: "Zero mining overcharge detonations allowed.",
    },
    FixerTemplate {
        style: "pyro_gauntlet",
        title: "Operation Terminus Iron-Run",
        brief: "High-stakes Pyro gauntlet from Checkmate Station (Monox) past Pyro V's moons to Ruin Station at Terminus — maximum alertness for KOS ambushers.",
        stages: &[
            ("monox", "Stage 1: Undock from Checkmate Station (Monox) with full decoy racks."),
            ("pyro v", "Stage 2: Slingshot past Pyro V / Ignis to shake pursuit."),
            ("terminus", "Stage 3: Dock intact at Ruin Station (Terminus)."),
        ],
        system: "Pyro",
        from_node: "Monox",
        to_node: "Terminus",
        distance_gm: 61.6,
        eta_label: "5m 28s",
        via_jump_point: false,
        time_limit_min: 25,
        challenge_rule: "Top off Quantum fuel at Checkmate before committing to Terminus!",
    },
];

#[derive(Default)]
pub struct FixerSandboxManager {
    pub active_op: Option<FixerOperation>,
}

impl FixerSandboxManager {
    pub fn generate_op(&mut self, style: &str, ship_name: &str, current_planet: &str, crew_count: usize) -> Value {
        let s_low = style.trim().to_lowercase();
        let mut matched: Vec<&FixerTemplate> = if s_low != "auto" && !s_low.is_empty() {
            FIXER_TEMPLATES
                .iter()
                .filter(|t| t.style.contains(&s_low) || s_low.contains(t.style))
                .collect()
        } else {
            Vec::new()
        };
        if matched.is_empty() {
            let p_low = current_planet.to_lowercase();
            if p_low.contains("pyro") || p_low.contains("bloom") || p_low.contains("monox") {
                matched = FIXER_TEMPLATES.iter().filter(|t| t.style == "pyro_gauntlet").collect();
            } else if p_low.contains("nyx") || p_low.contains("delamar") {
                matched = FIXER_TEMPLATES.iter().filter(|t| t.style == "industrial_heist").collect();
            } else {
                matched = FIXER_TEMPLATES.iter().collect();
            }
        }
        let mut rng = rand::thread_rng();
        let chosen = matched.choose(&mut rng).copied().unwrap_or(&FIXER_TEMPLATES[0]);
        let now = now_epoch();
        let crew_note = if crew_count > 1 {
            format!("Crew of {crew_count} aboard {ship_name}: man dorsal/ventral turrets during transit!")
        } else {
            format!("Solo helm in {ship_name}: keep Power Triangle ready on F5/F7.")
        };
        self.active_op = Some(FixerOperation {
            op_id: format!("fix_{}", &Uuid::new_v4().simple().to_string()[..6]),
            style: chosen.style.into(),
            title: chosen.title.into(),
            brief: chosen.brief.into(),
            crew_note,
            challenge_rule: chosen.challenge_rule.into(),
            stages: chosen
                .stages
                .iter()
                .map(|&(tok, lbl)| FixerStage {
                    target_token: tok.into(),
                    label: lbl.into(),
                    completed: false,
                })
                .collect(),
            current_stage_idx: 0,
            started_at: now,
            deadline_at: now + (chosen.time_limit_min * 60) as f64,
            status: "ACTIVE".into(),
            holo_route: json!({
                "system": chosen.system,
                "from_node": chosen.from_node,
                "to_node": chosen.to_node,
                "distance_gm": chosen.distance_gm,
                "eta_label": chosen.eta_label,
                "via_jump_point": chosen.via_jump_point,
                "fuel_ok": true,
            }),
        });
        self.status_json()
    }

    pub fn advance_stage_manual(&mut self) -> Value {
        if let Some(op) = &mut self.active_op {
            if op.status == "ACTIVE" && op.current_stage_idx < op.stages.len() {
                op.stages[op.current_stage_idx].completed = true;
                op.current_stage_idx += 1;
                if op.current_stage_idx >= op.stages.len() {
                    op.status = "COMPLETED".into();
                }
            }
        }
        self.status_json()
    }

    pub fn check_location_progress(&mut self, zone: &str, planet: &str) -> Option<Value> {
        let op = self.active_op.as_mut()?;
        if op.status != "ACTIVE" || op.current_stage_idx >= op.stages.len() {
            return None;
        }
        let loc_blob = format!("{zone} {planet}").to_lowercase();
        let tok = op.stages[op.current_stage_idx].target_token.to_lowercase();
        if loc_blob.contains(&tok) {
            op.stages[op.current_stage_idx].completed = true;
            op.current_stage_idx += 1;
            if op.current_stage_idx >= op.stages.len() {
                op.status = "COMPLETED".into();
                return Some(json!({
                    "kind": "FIXER_OP_COMPLETE",
                    "title": op.title,
                    "summary": format!("Fixer Operation Complete — '{}' nailed with all stages verified!", op.title),
                }));
            }
            let next_lbl = &op.stages[op.current_stage_idx].label;
            return Some(json!({
                "kind": "FIXER_STAGE_ADVANCE",
                "title": op.title,
                "summary": format!("Waypoint verified for {}! Next up: {next_lbl}", op.title),
            }));
        }
        None
    }

    pub fn clear(&mut self) -> Value {
        self.active_op = None;
        self.status_json()
    }

    pub fn status_json(&self) -> Value {
        let Some(op) = &self.active_op else {
            return json!({"active": false, "op": Value::Null});
        };
        let rem_sec = (op.deadline_at - now_epoch()).max(0.0).round() as u64;
        let mut op_val = serde_json::to_value(op).unwrap_or_else(|_| json!({}));
        if let Some(obj) = op_val.as_object_mut() {
            obj.insert("remaining_sec".into(), json!(rem_sec));
            obj.insert("remaining_formatted".into(), json!(format!("{:02}:{:02}", rem_sec / 60, rem_sec % 60)));
        }
        json!({
            "active": op.status == "ACTIVE",
            "op": op_val,
        })
    }
}

pub struct MacroSpec {
    pub id: &'static str,
    pub label: &'static str,
    pub actions: &'static [&'static str],
    pub mood: &'static str,
    pub spoken: &'static str,
}

pub const COCKPIT_VOICE_MACROS: &[MacroSpec] = &[
    MacroSpec {
        id: "red_alert",
        label: "Red Alert / Battle Stations",
        actions: &["set_master_mode_scm", "power_focus_shields", "equalize_shields", "target_nearest_hostile"],
        mood: "ALERT",
        spoken: "Red Alert! Switched to SCM, full capacitor to shields, quadrants equalized, locking nearest hostile!",
    },
    MacroSpec {
        id: "evade_torpedo",
        label: "Break Lock & Evade Torpedoes",
        actions: &["launch_decoy", "launch_noise", "set_master_mode_nav", "power_focus_thrusters"],
        mood: "ALERT",
        spoken: "Dumping decoy flare and chaff noise — switching to NAV with full power to thrusters! Burn orthogonal!",
    },
    MacroSpec {
        id: "prepare_dustoff",
        label: "Hot Dust-Off Launch",
        actions: &["set_master_mode_scm", "power_focus_thrusters", "toggle_landing_gear"],
        mood: "FOCUSED",
        spoken: "Dust-off checklist complete: SCM hot, thrusters boosted, gear retracting.",
    },
    MacroSpec {
        id: "landing_configuration",
        label: "ATC Approach & Landing Config",
        actions: &["set_master_mode_scm", "request_landing", "toggle_landing_gear", "toggle_lights"],
        mood: "CALM",
        spoken: "Approach configured: dropped to SCM, hailed local ATC, landing gear down, exterior spots on.",
    },
    MacroSpec {
        id: "mining_rig_hot",
        label: "Industrial Mining / Salvage Rig",
        actions: &["set_master_mode_scm", "toggle_mining_mode", "radar_ping"],
        mood: "CURIOUS",
        spoken: "Mining rig hot — SCM shields active, laser operator mode engaged, firing 360 scanner ping.",
    },
];

pub fn resolve_macro_id(query: &str) -> &'static str {
    let low = query.trim().to_lowercase().replace(['-', ' '], "_");
    for m in COCKPIT_VOICE_MACROS {
        if m.id == low {
            return m.id;
        }
    }
    if ["torpedo", "evade", "break", "escape", "run"].iter().any(|k| low.contains(k)) {
        return "evade_torpedo";
    }
    if ["dust", "takeoff", "launch", "depart"].iter().any(|k| low.contains(k)) {
        return "prepare_dustoff";
    }
    if ["land", "approach", "touchdown", "dock"].iter().any(|k| low.contains(k)) {
        return "landing_configuration";
    }
    if ["mine", "mining", "salvage"].iter().any(|k| low.contains(k)) {
        return "mining_rig_hot";
    }
    "red_alert"
}

pub fn execute_cockpit_macro(
    macro_query: &str,
    executor: &ActionExecutor,
    sim: &Mutex<TelemetrySimulator>,
    keybinds: &Mutex<ActionMapsProfile>,
    kb_enabled: bool,
    source: &str,
) -> Value {
    let mid = resolve_macro_id(macro_query);
    let spec = COCKPIT_VOICE_MACROS
        .iter()
        .find(|m| m.id == mid)
        .unwrap_or(&COCKPIT_VOICE_MACROS[0]);
    let receipts: Vec<Value> = spec
        .actions
        .iter()
        .map(|aid| executor.execute_ship_action(aid, json!({}), source, false, sim, keybinds, kb_enabled))
        .collect();
    json!({
        "macro_id": spec.id,
        "label": spec.label,
        "mood": spec.mood,
        "spoken": spec.spoken,
        "receipts": receipts,
    })
}

const TRIVIA_DECK: &[(&str, &str, &str)] = &[
    (
        "Quantum Trivia: Once raw Quantanium is scooped into your Prospector or MOLE saddlebags, how many minutes do you have before volatile cargo detonation?",
        "15 minutes (900 seconds).",
        "15,fifteen,900",
    ),
    (
        "Quantum Trivia: Which Drake medium fighter variant carries a Quantum Enforcement Device capable of dampening Quantum drives within roughly 2 kilometers?",
        "The Drake Cutlass Blue (alongside RSI Mantis and Scorpius Antares).",
        "cutlass blue,blue,mantis,antares",
    ),
    (
        "Quantum Trivia: What mining gadget attaches directly to a boulder in Star Citizen to slash rock resistance by 50 percent?",
        "The Sabir mining gadget.",
        "sabir",
    ),
    (
        "Quantum Trivia: Name the outlaw station tucked inside Terminus's orbit at the far outer edge of the Pyro system.",
        "Ruin Station (controlled by Rough & Ready / outlaw factions).",
        "ruin",
    ),
    (
        "Quantum Trivia: Which refinery method in Star Citizen takes the longest processing time per SCU, yet delivers the maximum ~95 percent pure ore yield?",
        "Dinyx Solventation.",
        "dinyx",
    ),
];

const LORE_DECK: &[(&str, &str)] = &[
    (
        "Pyro Gang Politics",
        "Bridge Lore Briefing: Pyro burned out its mining corporations centuries ago after flare storms stripped orbital infrastructure. Today, Rough & Ready holds the fuel chokepoints at Checkmate and Ruin Station, while Citizens for Prosperity and the Headhunters wage constant turf wars across Bloom and Monox.",
    ),
    (
        "RSI Perseus & Naval Line",
        "Bridge Lore Briefing: Before energy shields existed, Roberts Space Industries built the Perseus patrol gunship in 2528 to shred blockade runners with twin dual-Size-7 ballistic turrets. Even in 2956, sub-capital hulls respect its armor-piercing broadside.",
    ),
    (
        "Jump Point Physics",
        "Bridge Lore Briefing: Nick Croshaw discovered the first Jump Point in 2271 after noticing quantum anomalies near Sol. Modern Jump Drives stabilize the wormhole mouth, yet touching the tunnel walls in Pyro-Stanton transit still shears hull plating instantly.",
    ),
    (
        "Nyx & Levski Freeholders",
        "Bridge Lore Briefing: Levski inside the Delamar planetoid was founded by anti-Messer political activists seeking a stateless commune. Surrounded by the dense Glaciem Asteroid Ring, Nyx remains a haven for independent deep-space miners and smugglers.",
    ),
];

#[derive(Default)]
pub struct QuantumBridgeRadio {
    pub pending_trivia: Option<(String, String, String)>,
    pub trivia_idx: usize,
    pub lore_idx: usize,
}

impl QuantumBridgeRadio {
    pub fn next_segment(&mut self, mode: &str, guess: &str) -> Value {
        let m = mode.trim().to_lowercase();
        if m == "answer" || (!guess.trim().is_empty() && self.pending_trivia.is_some()) {
            let Some((_q, ans, kws)) = self.pending_trivia.take() else {
                return json!({
                    "mode": "info",
                    "spoken": "No active Quantum trivia question on the board — ask me to fire up a trivia round!",
                });
            };
            let g_low = guess.to_lowercase();
            let hit = kws
                .split(',')
                .map(str::trim)
                .filter(|k| !k.is_empty())
                .any(|k| g_low.contains(k));
            let verdict = if hit { "Spot on!" } else { "Not quite!" };
            return json!({
                "mode": "graded",
                "correct": hit,
                "spoken": format!("{verdict} The answer is: {ans}"),
            });
        }
        if m == "lore" {
            let (topic, brief) = LORE_DECK[self.lore_idx % LORE_DECK.len()];
            self.lore_idx += 1;
            return json!({
                "mode": "lore",
                "topic": topic,
                "spoken": brief,
            });
        }
        let (q, ans, kws) = TRIVIA_DECK[self.trivia_idx % TRIVIA_DECK.len()];
        self.trivia_idx += 1;
        self.pending_trivia = Some((q.into(), ans.into(), kws.into()));
        json!({
            "mode": "trivia",
            "question": q,
            "spoken": q,
        })
    }
}
