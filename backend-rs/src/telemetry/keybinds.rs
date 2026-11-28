//! Star Citizen `actionmaps.xml` Dual-HOSAS Importer, Explicit `kb1_ ` Unbind Guard & Opt-In Foreground Keybind Dispatch.

use quick_xml::events::Event;
use quick_xml::Reader;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const DEFAULT_BINDINGS: &[(&str, &str, &str, &str)] = &[
    ("toggle_landing_gear", "Landing Gear", "spaceship_movement", "v_toggle_landing_system"),
    ("toggle_doors", "Ship Doors / Ramps", "spaceship_general", "v_toggle_all_doors"),
    ("toggle_lights", "Exterior Lights", "spaceship_general", "v_lights"),
    ("toggle_vtol", "VTOL Thrusters", "spaceship_movement", "v_ifcs_toggle_vtol"),
    ("set_master_mode_scm", "Master Mode SCM", "spaceship_general", "v_master_mode_cycle_long"),
    ("set_master_mode_nav", "Master Mode NAV", "spaceship_general", "v_master_mode_cycle_long"),
    ("request_landing", "Hail ATC / Landing", "spaceship_general", "v_atc_request_landing"),
    ("spool_quantum", "Engage Quantum", "spaceship_quantum", "v_toggle_qdrive_engagement"),
    ("toggle_cruise_control", "Cruise Control", "spaceship_movement", "v_ifcs_toggle_cruise_control"),
    ("launch_decoy", "Launch Decoy Flare", "spaceship_defensive", "v_weapon_countermeasure_decoy_launch"),
    ("launch_noise", "Deploy Noise Field", "spaceship_defensive", "v_weapon_countermeasure_noise_launch"),
    ("target_nearest_hostile", "Target Nearest Hostile", "spaceship_targeting_advanced", "v_target_cycle_hostile_reset"),
    ("radar_ping", "Active Radar Ping", "spaceship_radar", "v_invoke_ping"),
    ("toggle_mining_mode", "Mining Mode", "spaceship_mining", "v_toggle_mining_mode"),
    ("cycle_gimbal_mode", "Cycle Gimbal Mode", "spaceship_weapons", "v_weapon_gimbal_mode_cycle_all"),
];

const DEFAULT_KEY_FOR_ACTION: &[(&str, &str)] = &[
    ("toggle_landing_gear", "n"),
    ("toggle_doors", "k"),
    ("toggle_lights", "l"),
    ("toggle_vtol", "k"),
    ("set_master_mode_scm", "b"),
    ("set_master_mode_nav", "b"),
    ("request_landing", "alt+n"),
    ("spool_quantum", "b"),
    ("toggle_cruise_control", "alt+c"),
    ("launch_decoy", "h"),
    ("launch_noise", "j"),
    ("target_nearest_hostile", "5"),
    ("radar_ping", "tab"),
    ("toggle_mining_mode", "m"),
    ("cycle_gimbal_mode", "g"),
];

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ActionMapsProfile {
    pub xml_found: bool,
    pub xml_path: String,
    pub profile_name: String,
    pub devices: Vec<String>,
    /// Keyed by `(actionmap, action_name)` -> `Some(combo)` for custom kb1 bind, `None` for explicit `kb1_ ` unbind!
    kb_overrides: HashMap<(String, String), Option<String>>,
    hosas_binds: HashMap<(String, String), Vec<String>>,
}

pub fn discover_actionmaps_path(configured_exe: &str) -> Option<PathBuf> {
    let trimmed = configured_exe.trim().trim_matches('"');
    if !trimmed.is_empty() {
        let p = PathBuf::from(trimmed);
        if let Some(live_dir) = p.parent().and_then(Path::parent) {
            let cand = live_dir.join(r"user\client\0\Profiles\default\actionmaps.xml");
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    for drive in ["G:", "C:", "D:", "E:", "F:"] {
        for rel in [
            r"StarCitizen\LIVE\user\client\0\Profiles\default\actionmaps.xml",
            r"Roberts Space Industries\StarCitizen\LIVE\user\client\0\Profiles\default\actionmaps.xml",
            r"Program Files\Roberts Space Industries\StarCitizen\LIVE\user\client\0\Profiles\default\actionmaps.xml",
            r"Games\StarCitizen\LIVE\user\client\0\Profiles\default\actionmaps.xml",
        ] {
            let cand = PathBuf::from(format!("{drive}\\{rel}"));
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    None
}

impl ActionMapsProfile {
    pub fn load_auto(configured_exe: &str) -> Self {
        let mut prof = Self::default();
        if let Some(path) = discover_actionmaps_path(configured_exe) {
            if let Ok(xml) = std::fs::read_to_string(&path) {
                prof.xml_found = true;
                prof.xml_path = path.to_string_lossy().to_string();
                prof.load_xml_str(&xml);
            }
        }
        prof
    }

    pub fn load_xml_str(&mut self, xml: &str) {
        let mut reader = Reader::from_str(xml);
        let mut buf = Vec::new();
        let mut cur_map = String::new();
        let mut cur_action = String::new();

        loop {
            match reader.read_event_into(&mut buf) {
                Ok(Event::Start(e)) | Ok(Event::Empty(e)) => {
                    let tag = String::from_utf8_lossy(e.name().as_ref()).to_string();
                    match tag.as_str() {
                        "ActionProfiles" => {
                            for attr in e.attributes().flatten() {
                                if attr.key.as_ref() == b"profileName" {
                                    self.profile_name = String::from_utf8_lossy(&attr.value).to_string();
                                }
                            }
                        }
                        "deviceoptions" => {
                            for attr in e.attributes().flatten() {
                                if attr.key.as_ref() == b"name" {
                                    let raw = String::from_utf8_lossy(&attr.value).to_string();
                                    let clean = raw.split('{').next().unwrap_or(&raw).trim().to_string();
                                    if !clean.is_empty() && !self.devices.contains(&clean) {
                                        self.devices.push(clean);
                                    }
                                }
                            }
                        }
                        "actionmap" => {
                            cur_map.clear();
                            for attr in e.attributes().flatten() {
                                if attr.key.as_ref() == b"name" {
                                    cur_map = String::from_utf8_lossy(&attr.value).to_string();
                                }
                            }
                        }
                        "action" => {
                            cur_action.clear();
                            for attr in e.attributes().flatten() {
                                if attr.key.as_ref() == b"name" {
                                    cur_action = String::from_utf8_lossy(&attr.value).to_string();
                                }
                            }
                        }
                        "rebind" => {
                            if !cur_map.is_empty() && !cur_action.is_empty() {
                                for attr in e.attributes().flatten() {
                                    if attr.key.as_ref() == b"input" {
                                        let inp = String::from_utf8_lossy(&attr.value).to_string();
                                        let key = (cur_map.clone(), cur_action.clone());
                                        if let Some(kb) = inp.strip_prefix("kb1_") {
                                            let trimmed = kb.trim();
                                            if trimmed.is_empty() {
                                                self.kb_overrides.insert(key, None);
                                            } else {
                                                self.kb_overrides.insert(key, Some(trimmed.to_lowercase()));
                                            }
                                        } else if inp.starts_with("js") && !inp.trim_end().ends_with('_') {
                                            self.hosas_binds.entry(key).or_default().push(inp);
                                        }
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                }
                Ok(Event::Eof) => break,
                Err(_) => break,
                _ => {}
            }
            buf.clear();
        }
    }

    pub fn resolve_binding(&self, action_id: &str) -> Value {
        let meta = DEFAULT_BINDINGS.iter().find(|(id, _, _, _)| *id == action_id);
        let Some((_, label, sc_map, sc_act)) = meta else {
            return json!({
                "action_id": action_id,
                "supported": false,
                "dispatchable": false,
                "source": "unsupported",
                "combo": "",
                "key_label": "",
                "hosas_bindings": [],
                "sc_action": "",
            });
        };
        let key = ((*sc_map).to_string(), (*sc_act).to_string());
        let hosas = self.hosas_binds.get(&key).cloned().unwrap_or_default();
        let default_combo = DEFAULT_KEY_FOR_ACTION
            .iter()
            .find(|(id, _)| *id == action_id)
            .map(|(_, k)| *k)
            .unwrap_or("");

        if let Some(opt_kb) = self.kb_overrides.get(&key) {
            match opt_kb {
                Some(custom) => json!({
                    "action_id": action_id,
                    "label": label,
                    "supported": true,
                    "dispatchable": true,
                    "source": "actionmaps_custom",
                    "combo": custom,
                    "key_label": custom.to_uppercase(),
                    "hosas_bindings": hosas,
                    "sc_action": format!("{sc_map}.{sc_act}"),
                }),
                None => json!({
                    "action_id": action_id,
                    "label": label,
                    "supported": true,
                    "dispatchable": false,
                    "source": "hosas_only_kb_unbound",
                    "combo": "",
                    "key_label": "HOSAS ONLY (KB UNBOUND)",
                    "hosas_bindings": hosas,
                    "sc_action": format!("{sc_map}.{sc_act}"),
                }),
            }
        } else {
            json!({
                "action_id": action_id,
                "label": label,
                "supported": true,
                "dispatchable": !default_combo.is_empty(),
                "source": "sc_default",
                "combo": default_combo,
                "key_label": default_combo.to_uppercase(),
                "hosas_bindings": hosas,
                "sc_action": format!("{sc_map}.{sc_act}"),
            })
        }
    }

    pub fn detect_ptt_conflicts(&self, ptt_key: &str) -> Vec<String> {
        let p = ptt_key.trim().to_lowercase();
        if p.is_empty() {
            return Vec::new();
        }
        let mut conflicts = Vec::new();
        for ((map, act), opt_kb) in &self.kb_overrides {
            if let Some(kb) = opt_kb {
                if kb.to_lowercase() == p {
                    conflicts.push(format!("{map}.{act}"));
                }
            }
        }
        conflicts.sort();
        conflicts
    }

    pub fn status_json(&self, ptt_key: &str) -> Value {
        let bindings: Vec<Value> = DEFAULT_BINDINGS
            .iter()
            .map(|(id, _, _, _)| self.resolve_binding(id))
            .collect();
        let custom_count = self.kb_overrides.values().filter(|v| v.is_some()).count();
        let unbound_count = self.kb_overrides.values().filter(|v| v.is_none()).count();
        json!({
            "xml_found": self.xml_found,
            "xml_path": self.xml_path,
            "profile_name": self.profile_name,
            "devices": self.devices,
            "custom_rebinds_count": custom_count,
            "kb_unbound_hosas_only_count": unbound_count,
            "ptt_key": ptt_key,
            "ptt_conflicts": self.detect_ptt_conflicts(ptt_key),
            "bindings": bindings,
        })
    }
}
