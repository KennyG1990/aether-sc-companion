//! Star Citizen `actionmaps.xml` Dual-HOSAS Importer, Explicit `kb1_ ` Unbind Guard & Opt-In Foreground Keybind Dispatch.

use quick_xml::events::Event;
use quick_xml::Reader;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

struct BindingSpec {
    action_id: &'static str,
    label: &'static str,
    candidates: &'static [(&'static str, &'static str)],
    default_combo: &'static str,
}

const DEFAULT_BINDINGS: &[BindingSpec] = &[
    BindingSpec { action_id: "toggle_landing_gear", label: "Landing Gear", candidates: &[("spaceship_movement", "v_toggle_landing_system")], default_combo: "n" },
    BindingSpec { action_id: "toggle_doors", label: "Ship Doors / Ramps", candidates: &[("spaceship_general", "v_toggle_all_doors")], default_combo: "k" },
    BindingSpec { action_id: "toggle_lights", label: "Exterior Lights", candidates: &[("spaceship_general", "v_lights"), ("lights_controller", "v_lights")], default_combo: "l" },
    BindingSpec { action_id: "toggle_vtol", label: "VTOL Thrusters", candidates: &[("spaceship_movement", "v_ifcs_toggle_vtol")], default_combo: "k" },
    BindingSpec { action_id: "set_master_mode_scm", label: "Master Mode SCM", candidates: &[("spaceship_general", "v_master_mode_cycle_long")], default_combo: "b" },
    BindingSpec { action_id: "set_master_mode_nav", label: "Master Mode NAV", candidates: &[("spaceship_general", "v_master_mode_cycle_long")], default_combo: "b" },
    BindingSpec { action_id: "request_landing", label: "Hail ATC / Landing", candidates: &[("spaceship_general", "v_atc_request_landing")], default_combo: "alt+n" },
    BindingSpec { action_id: "spool_quantum", label: "Engage Quantum", candidates: &[("spaceship_quantum", "v_toggle_qdrive_engagement")], default_combo: "b" },
    BindingSpec { action_id: "toggle_cruise_control", label: "Cruise Control", candidates: &[("spaceship_movement", "v_ifcs_toggle_cruise_control")], default_combo: "alt+c" },
    BindingSpec { action_id: "launch_decoy", label: "Launch Decoy Flare", candidates: &[("spaceship_defensive", "v_weapon_countermeasure_decoy_launch")], default_combo: "h" },
    BindingSpec { action_id: "launch_noise", label: "Deploy Noise Field", candidates: &[("spaceship_defensive", "v_weapon_countermeasure_noise_launch")], default_combo: "j" },
    BindingSpec { action_id: "target_nearest_hostile", label: "Target Nearest Hostile", candidates: &[("spaceship_targeting_advanced", "v_target_cycle_hostile_reset")], default_combo: "5" },
    BindingSpec { action_id: "radar_ping", label: "Active Radar Ping", candidates: &[("spaceship_radar", "v_invoke_ping")], default_combo: "tab" },
    BindingSpec { action_id: "toggle_mining_mode", label: "Mining Mode", candidates: &[("spaceship_mining", "v_toggle_mining_mode")], default_combo: "m" },
    BindingSpec { action_id: "cycle_gimbal_mode", label: "Cycle Gimbal Mode", candidates: &[("spaceship_weapons", "v_weapon_gimbal_mode_cycle_all")], default_combo: "g" },
    // Star Citizen 4.x Engineering Power & Reactor Controls
    BindingSpec { action_id: "power_master_toggle", label: "Master Power Toggle", candidates: &[("spaceship_power", "v_power_toggle")], default_combo: "u" },
    BindingSpec { action_id: "power_master_on", label: "Master Power ON", candidates: &[("spaceship_power", "v_power_set_on"), ("spaceship_power", "v_power_toggle_on"), ("spaceship_power", "v_power_toggle")], default_combo: "u" },
    BindingSpec { action_id: "power_master_off", label: "Master Power OFF", candidates: &[("spaceship_power", "v_power_set_off"), ("spaceship_power", "v_power_toggle_off"), ("spaceship_power", "v_power_toggle")], default_combo: "u" },
    BindingSpec { action_id: "power_weapons_toggle", label: "Weapons Power Toggle", candidates: &[("spaceship_power", "v_power_toggle_weapons")], default_combo: "p" },
    BindingSpec { action_id: "power_weapons_on", label: "Weapons Power ON", candidates: &[("spaceship_power", "v_power_set_weapons_on"), ("spaceship_power", "v_power_toggle_weapons_on"), ("spaceship_power", "v_power_toggle_weapons")], default_combo: "p" },
    BindingSpec { action_id: "power_weapons_off", label: "Weapons Power OFF", candidates: &[("spaceship_power", "v_power_set_weapons_off"), ("spaceship_power", "v_power_toggle_weapons_off"), ("spaceship_power", "v_power_toggle_weapons")], default_combo: "p" },
    BindingSpec { action_id: "power_thrusters_toggle", label: "Thrusters Power Toggle", candidates: &[("spaceship_power", "v_power_toggle_thrusters")], default_combo: "i" },
    BindingSpec { action_id: "power_thrusters_on", label: "Thrusters Power ON", candidates: &[("spaceship_power", "v_power_set_thrusters_on"), ("spaceship_power", "v_power_toggle_thrusters_on"), ("spaceship_power", "v_power_toggle_thrusters")], default_combo: "i" },
    BindingSpec { action_id: "power_thrusters_off", label: "Thrusters Power OFF", candidates: &[("spaceship_power", "v_power_set_thrusters_off"), ("spaceship_power", "v_power_toggle_thrusters_off"), ("spaceship_power", "v_power_toggle_thrusters")], default_combo: "i" },
    BindingSpec { action_id: "power_shields_toggle", label: "Shields Power Toggle", candidates: &[("spaceship_power", "v_power_toggle_shields")], default_combo: "o" },
    BindingSpec { action_id: "power_shields_on", label: "Shields Power ON", candidates: &[("spaceship_power", "v_power_set_shields_on"), ("spaceship_power", "v_power_toggle_shields_on"), ("spaceship_power", "v_power_toggle_shields")], default_combo: "o" },
    BindingSpec { action_id: "power_shields_off", label: "Shields Power OFF", candidates: &[("spaceship_power", "v_power_set_shields_off"), ("spaceship_power", "v_power_toggle_shields_off"), ("spaceship_power", "v_power_toggle_shields")], default_combo: "o" },
    BindingSpec { action_id: "power_focus_weapons", label: "Power Max: Weapons", candidates: &[("spaceship_power", "v_engineering_assignment_weapons_max"), ("spaceship_power", "v_power_focus_weapons"), ("spaceship_power", "v_engineering_assignment_weapons_increase")], default_combo: "f5" },
    BindingSpec { action_id: "power_focus_thrusters", label: "Power Max: Thrusters", candidates: &[("spaceship_power", "v_engineering_assignment_engine_max"), ("spaceship_power", "v_power_focus_thrusters"), ("spaceship_power", "v_engineering_assignment_engine_increase")], default_combo: "f6" },
    BindingSpec { action_id: "power_focus_shields", label: "Power Max: Shields", candidates: &[("spaceship_power", "v_engineering_assignment_shields_max"), ("spaceship_power", "v_power_focus_shields"), ("spaceship_power", "v_engineering_assignment_shields_increase")], default_combo: "f7" },
    BindingSpec { action_id: "power_reset_focus", label: "Power Reset Balanced", candidates: &[("spaceship_power", "v_engineering_assignment_reset"), ("spaceship_power", "v_power_reset_focus")], default_combo: "f8" },
    BindingSpec { action_id: "power_weapons_inc", label: "Weapons Pips +1", candidates: &[("spaceship_power", "v_engineering_assignment_weapons_increase")], default_combo: "f5" },
    BindingSpec { action_id: "power_weapons_dec", label: "Weapons Pips -1", candidates: &[("spaceship_power", "v_engineering_assignment_weapons_decrease")], default_combo: "lalt+f5" },
    BindingSpec { action_id: "power_thrusters_inc", label: "Thrusters Pips +1", candidates: &[("spaceship_power", "v_engineering_assignment_engine_increase")], default_combo: "f6" },
    BindingSpec { action_id: "power_thrusters_dec", label: "Thrusters Pips -1", candidates: &[("spaceship_power", "v_engineering_assignment_engine_decrease")], default_combo: "lalt+f6" },
    BindingSpec { action_id: "power_shields_inc", label: "Shields Pips +1", candidates: &[("spaceship_power", "v_engineering_assignment_shields_increase")], default_combo: "f7" },
    BindingSpec { action_id: "power_shields_dec", label: "Shields Pips -1", candidates: &[("spaceship_power", "v_engineering_assignment_shields_decrease")], default_combo: "lalt+f7" },
    BindingSpec { action_id: "power_throttle_up", label: "Power Throttle Up", candidates: &[("spaceship_power", "v_power_throttle_up")], default_combo: "" },
    BindingSpec { action_id: "power_throttle_down", label: "Power Throttle Down", candidates: &[("spaceship_power", "v_power_throttle_down")], default_combo: "" },
    BindingSpec { action_id: "power_throttle_max", label: "Power Throttle Max", candidates: &[("spaceship_power", "v_power_throttle_max")], default_combo: "" },
    BindingSpec { action_id: "power_throttle_min", label: "Power Throttle Min", candidates: &[("spaceship_power", "v_power_throttle_min")], default_combo: "" },
    BindingSpec { action_id: "shield_raise_front", label: "Boost Front Shield", candidates: &[("spaceship_defensive", "v_shield_raise_level_forward"), ("spaceship_shields", "v_shield_raise_level_forward")], default_combo: "np_8" },
    BindingSpec { action_id: "shield_raise_back", label: "Boost Rear Shield", candidates: &[("spaceship_defensive", "v_shield_raise_level_back"), ("spaceship_shields", "v_shield_raise_level_back")], default_combo: "np_2" },
    BindingSpec { action_id: "shield_raise_left", label: "Boost Port Shield", candidates: &[("spaceship_defensive", "v_shield_raise_level_left"), ("spaceship_shields", "v_shield_raise_level_left")], default_combo: "np_4" },
    BindingSpec { action_id: "shield_raise_right", label: "Boost Starboard Shield", candidates: &[("spaceship_defensive", "v_shield_raise_level_right"), ("spaceship_shields", "v_shield_raise_level_right")], default_combo: "np_6" },
    BindingSpec { action_id: "equalize_shields", label: "Equalize Shields", candidates: &[("spaceship_defensive", "v_shield_reset_level"), ("spaceship_shields", "v_shield_reset_level")], default_combo: "np_5" },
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
    for dir in crate::telemetry::grpc_bridge::candidate_sc_install_dirs() {
        let cand = dir.join(r"user\client\0\Profiles\default\actionmaps.xml");
        if cand.is_file() {
            return Some(cand);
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
        let Some(spec) = DEFAULT_BINDINGS.iter().find(|b| b.action_id == action_id) else {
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

        let mut hosas: Vec<String> = Vec::new();
        let mut custom_found: Option<(String, String)> = None;
        let mut explicit_unbound: Option<String> = None;

        for &(sc_map, sc_act) in spec.candidates {
            let key = (sc_map.to_string(), sc_act.to_string());
            if let Some(binds) = self.hosas_binds.get(&key) {
                for b in binds {
                    if !hosas.contains(b) {
                        hosas.push(b.clone());
                    }
                }
            }
            if let Some(opt_kb) = self.kb_overrides.get(&key) {
                match opt_kb {
                    Some(custom) if custom_found.is_none() => {
                        custom_found = Some((custom.clone(), format!("{sc_map}.{sc_act}")));
                    }
                    None if explicit_unbound.is_none() => {
                        explicit_unbound = Some(format!("{sc_map}.{sc_act}"));
                    }
                    _ => {}
                }
            }
        }

        let primary_sc = spec
            .candidates
            .first()
            .map(|(m, a)| format!("{m}.{a}"))
            .unwrap_or_default();

        if let Some((custom, sc_action)) = custom_found {
            json!({
                "action_id": action_id,
                "label": spec.label,
                "supported": true,
                "dispatchable": true,
                "source": "actionmaps_custom",
                "combo": custom,
                "key_label": custom.to_uppercase(),
                "hosas_bindings": hosas,
                "sc_action": sc_action,
            })
        } else if let Some(sc_action) = explicit_unbound {
            json!({
                "action_id": action_id,
                "label": spec.label,
                "supported": true,
                "dispatchable": false,
                "source": "hosas_only_kb_unbound",
                "combo": "",
                "key_label": if hosas.is_empty() { "KB UNBOUND" } else { "HOSAS ONLY (KB UNBOUND)" },
                "hosas_bindings": hosas,
                "sc_action": sc_action,
            })
        } else {
            json!({
                "action_id": action_id,
                "label": spec.label,
                "supported": true,
                "dispatchable": !spec.default_combo.is_empty(),
                "source": if spec.default_combo.is_empty() { "unbound_default" } else { "sc_default" },
                "combo": spec.default_combo,
                "key_label": spec.default_combo.to_uppercase(),
                "hosas_bindings": hosas,
                "sc_action": primary_sc,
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

    /// Dispatches a CryEngine keyboard scan-code combo to `StarCitizen.exe` ONLY if `StarCitizen.exe` owns the foreground window.
    /// 100% EAC-safe: uses `CreateToolhelp32Snapshot` + `GetForegroundWindow` -> `SendInput` (`KEYEVENTF_SCANCODE`). Zero `OpenProcess`.
    pub fn dispatch_to_starcitizen(&self, action_id: &str, repeat_taps: u8) -> (bool, String) {
        let resolved = self.resolve_binding(action_id);
        if resolved["supported"].as_bool() != Some(true) {
            return (false, format!("Unsupported action '{action_id}'."));
        }
        if resolved["dispatchable"].as_bool() != Some(true) {
            let reason = resolved["key_label"].as_str().unwrap_or("Unbound");
            return (false, format!("Keybind dispatch skipped ({reason})."));
        }
        let combo = resolved["combo"].as_str().unwrap_or("");
        let Some((keys, xbtn)) = parse_cry_combo(combo) else {
            return (false, format!("Unsupported key combo '{combo}'."));
        };
        send_sc_foreground_input(
            &keys,
            xbtn,
            repeat_taps.clamp(1, 8),
            resolved["key_label"].as_str().unwrap_or(combo),
        )
    }

    pub fn status_json(&self, ptt_key: &str) -> Value {
        let bindings: Vec<Value> = DEFAULT_BINDINGS
            .iter()
            .map(|b| self.resolve_binding(b.action_id))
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

fn cry_token_scancode(tok: &str) -> Option<(u16, bool)> {
    Some(match tok {
        "escape" => (0x01, false),
        "1" => (0x02, false),
        "2" => (0x03, false),
        "3" => (0x04, false),
        "4" => (0x05, false),
        "5" => (0x06, false),
        "6" => (0x07, false),
        "7" => (0x08, false),
        "8" => (0x09, false),
        "9" => (0x0A, false),
        "0" => (0x0B, false),
        "minus" => (0x0C, false),
        "equals" => (0x0D, false),
        "backspace" => (0x0E, false),
        "tab" => (0x0F, false),
        "q" => (0x10, false),
        "w" => (0x11, false),
        "e" => (0x12, false),
        "r" => (0x13, false),
        "t" => (0x14, false),
        "y" => (0x15, false),
        "u" => (0x16, false),
        "i" => (0x17, false),
        "o" => (0x18, false),
        "p" => (0x19, false),
        "lbracket" => (0x1A, false),
        "rbracket" => (0x1B, false),
        "return" | "enter" => (0x1C, false),
        "lctrl" | "ctrl" => (0x1D, false),
        "rctrl" => (0x1D, true),
        "a" => (0x1E, false),
        "s" => (0x1F, false),
        "d" => (0x20, false),
        "f" => (0x21, false),
        "g" => (0x22, false),
        "h" => (0x23, false),
        "j" => (0x24, false),
        "k" => (0x25, false),
        "l" => (0x26, false),
        "semicolon" => (0x27, false),
        "apostrophe" => (0x28, false),
        "grave" => (0x29, false),
        "lshift" | "shift" => (0x2A, false),
        "backslash" => (0x2B, false),
        "z" => (0x2C, false),
        "x" => (0x2D, false),
        "c" => (0x2E, false),
        "v" => (0x2F, false),
        "b" => (0x30, false),
        "n" => (0x31, false),
        "m" => (0x32, false),
        "comma" => (0x33, false),
        "period" => (0x34, false),
        "slash" => (0x35, false),
        "rshift" => (0x36, false),
        "np_multiply" => (0x37, false),
        "lalt" | "alt" => (0x38, false),
        "ralt" => (0x38, true),
        "space" => (0x39, false),
        "capslock" => (0x3A, false),
        "f1" => (0x3B, false),
        "f2" => (0x3C, false),
        "f3" => (0x3D, false),
        "f4" => (0x3E, false),
        "f5" => (0x3F, false),
        "f6" => (0x40, false),
        "f7" => (0x41, false),
        "f8" => (0x42, false),
        "f9" => (0x43, false),
        "f10" => (0x44, false),
        "np_7" => (0x47, false),
        "np_8" => (0x48, false),
        "np_9" => (0x49, false),
        "np_subtract" => (0x4A, false),
        "np_4" => (0x4B, false),
        "np_5" => (0x4C, false),
        "np_6" => (0x4D, false),
        "np_add" => (0x4E, false),
        "np_1" => (0x4F, false),
        "np_2" => (0x50, false),
        "np_3" => (0x51, false),
        "np_0" => (0x52, false),
        "np_period" => (0x53, false),
        "f11" => (0x57, false),
        "f12" => (0x58, false),
        "np_enter" => (0x1C, true),
        "np_divide" => (0x35, true),
        "home" => (0x47, true),
        "up" => (0x48, true),
        "pgup" => (0x49, true),
        "left" => (0x4B, true),
        "right" => (0x4D, true),
        "end" => (0x4F, true),
        "down" => (0x50, true),
        "pgdn" => (0x51, true),
        "insert" => (0x52, true),
        "delete" => (0x53, true),
        _ => return None,
    })
}

pub fn parse_cry_combo(combo: &str) -> Option<(Vec<(u16, bool)>, Option<u32>)> {
    let clean = combo.trim().to_lowercase();
    if clean.is_empty() {
        return None;
    }
    let mut keys = Vec::new();
    let mut xbtn = None;
    for raw_part in clean.split('+') {
        let p = raw_part.trim();
        if p.is_empty() {
            continue;
        }
        if p == "mouse4" {
            xbtn = Some(1);
        } else if p == "mouse5" {
            xbtn = Some(2);
        } else {
            keys.push(cry_token_scancode(p)?);
        }
    }
    if keys.is_empty() && xbtn.is_none() {
        None
    } else {
        Some((keys, xbtn))
    }
}

#[cfg(windows)]
fn starcitizen_pid_snapshot() -> Option<u32> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE || snap.is_null() {
            return None;
        }
        let mut pe: PROCESSENTRY32W = std::mem::zeroed();
        pe.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut found = None;
        if Process32FirstW(snap, &mut pe) != 0 {
            loop {
                let len = pe.szExeFile.iter().position(|&c| c == 0).unwrap_or(pe.szExeFile.len());
                let name = String::from_utf16_lossy(&pe.szExeFile[..len]);
                if name.eq_ignore_ascii_case("StarCitizen.exe") {
                    found = Some(pe.th32ProcessID);
                    break;
                }
                if Process32NextW(snap, &mut pe) == 0 {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
        found
    }
}

#[cfg(windows)]
fn send_sc_foreground_input(
    keys: &[(u16, bool)],
    xbtn: Option<u32>,
    repeat_taps: u8,
    label: &str,
) -> (bool, String) {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
        KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE, MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, MOUSEINPUT,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

    let Some(sc_pid) = starcitizen_pid_snapshot() else {
        return (false, format!("StarCitizen.exe is not running (resolved {label})."));
    };
    let fg_pid = unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            0
        } else {
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, &mut pid);
            pid
        }
    };
    if fg_pid != sc_pid {
        return (
            false,
            format!("StarCitizen.exe is in background — suppressed {label} until game window is focused."),
        );
    }

    let make_key = |scan: u16, ext: bool, up: bool| -> INPUT {
        let mut flags = KEYEVENTF_SCANCODE;
        if ext {
            flags |= KEYEVENTF_EXTENDEDKEY;
        }
        if up {
            flags |= KEYEVENTF_KEYUP;
        }
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: 0,
                    wScan: scan,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        }
    };
    let make_xbtn = |btn: u32, up: bool| -> INPUT {
        INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx: 0,
                    dy: 0,
                    mouseData: btn,
                    dwFlags: if up { MOUSEEVENTF_XUP } else { MOUSEEVENTF_XDOWN },
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        }
    };

    for _ in 0..repeat_taps {
        let mut seq = Vec::new();
        for &(scan, ext) in keys {
            seq.push(make_key(scan, ext, false));
        }
        if let Some(btn) = xbtn {
            seq.push(make_xbtn(btn, false));
        }
        if let Some(btn) = xbtn {
            seq.push(make_xbtn(btn, true));
        }
        for &(scan, ext) in keys.iter().rev() {
            seq.push(make_key(scan, ext, true));
        }
        let sent = unsafe { SendInput(seq.len() as u32, seq.as_ptr(), std::mem::size_of::<INPUT>() as i32) };
        if sent == 0 {
            return (false, format!("Win32 SendInput rejected {label}."));
        }
        if repeat_taps > 1 {
            std::thread::sleep(std::time::Duration::from_millis(28));
        }
    }
    (
        true,
        format!("Sent {label} x{repeat_taps} to StarCitizen.exe (PID {sc_pid})."),
    )
}

#[cfg(not(windows))]
fn send_sc_foreground_input(
    _keys: &[(u16, bool)],
    _xbtn: Option<u32>,
    _repeat_taps: u8,
    label: &str,
) -> (bool, String) {
    (false, format!("Foreground SendInput ({label}) only available on Windows."))
}
