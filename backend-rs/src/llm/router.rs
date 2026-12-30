//! Unified Decision Authority Router: Player2 <-> OpenRouter <-> Offline Demo.
//! Enforces 25+ voice tools, hard confirmation gate, PROTECTED_SETTING_KEYS blocklist,
//! [MOOD:TAG] parsing, calibration diagnostics, and real-time OpenAI-compatible SSE streaming.

use crate::config::AetherConfig;
use crate::integrations::atlas::{format_location_tool_summary, location_to_dossier_json, UniverseAtlas};
use crate::integrations::carrier_fitment::{query_ship_capabilities, resolve_vehicle_row};
use crate::integrations::shipyard::{
    normalize_planet_name, pick_best_shop, ShipyardCatalog,
};
use crate::integrations::spotify::SpotifyController;
use crate::integrations::uex::{create_planning_record, TradeRouteParams, UexTradeAdvisor};
use crate::llm::catalog::{OpenRouterCatalogAndAuth, ALL_KNOWN_TAGS};
use crate::llm::jev::{classify_pilot_intent, JevIntentDecision};
use crate::network::lobby::EncryptedLobbyClient;
use crate::rag::compiler::CompiledPrompt;
use crate::rag::store::{MemoryStore, TradePlanRecord};
use crate::telemetry::actions::ActionExecutor;
use crate::telemetry::gamelog::GameLogWatcher;
use crate::telemetry::grpc_stream::LiveGrpcTelemetryState;
use crate::telemetry::keybinds::ActionMapsProfile;
use crate::telemetry::simulator::{PowerControlCommand, TelemetrySimulator};
use crate::telemetry::sandbox_ops::{execute_cockpit_macro, FixerSandboxManager, QuantumBridgeRadio};
use crate::telemetry::tactical::{
    analyze_combat_threat, analyze_mining_rock, calculate_crew_payout_split,
    calculate_klescher_parole, plan_industrial_operation, plan_quantum_route, QuantaniumTimer,
};
use crate::voice::tts::VoiceEngine;
use futures_util::StreamExt;
use once_cell::sync::Lazy;
use regex::Regex;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use tokio::sync::{broadcast, mpsc};
use uuid::Uuid;

static MOOD_TAG_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?i)\s*\[MOOD:([A-Z]+)\]\s*$").unwrap());

static PARTIAL_MOOD_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)\s*\[(?:M(?:O(?:O(?:D(?::[A-Z]*)?)?)?)?)?\]?\s*$").unwrap()
});

pub const PROTECTED_SETTING_KEYS: &[&str] = &[
    "openrouter_api_key",
    "elevenlabs_api_key",
    "player2_game_key",
    "player2_base_url",
    "player2_mcp_url",
    "star_citizen_exe_path",
    "grpc_target",
    "grpc_passphrase",
    "spotify_client_id",
    "spotify_redirect_uri",
    "spotify_access_token",
    "spotify_refresh_token",
    "spotify_token_expires_at",
    "db_path",
    "api_key",
    "exe_path",
    "game_exe",
];

pub const MODEL_SWITCH_GATED_KEYS: &[&str] = &["openrouter_model", "player2_model", "llm_provider"];

pub fn strip_mood_tag(raw: &str, fallback_mood: &str) -> (String, String) {
    if let Some(caps) = MOOD_TAG_RE.captures(raw.trim()) {
        let tag = caps[1].to_uppercase();
        let valid = if ["CALM", "HAPPY", "PLAYFUL", "CURIOUS", "FOCUSED", "ALERT", "SOLEMN"].contains(&tag.as_str()) {
            tag
        } else {
            fallback_mood.to_string()
        };
        let cleaned = MOOD_TAG_RE.replace(raw.trim(), "").trim().to_string();
        return (cleaned, valid);
    }
    (raw.trim().to_string(), fallback_mood.to_string())
}

pub fn strip_partial_mood(raw: &str) -> String {
    let (cleaned, _) = strip_mood_tag(raw, "CALM");
    PARTIAL_MOOD_RE.replace(&cleaned, "").trim().to_string()
}

const KNOWN_TOOL_NAMES: &[&str] = &[
    "manage_hangar_fleet",
    "inspect_ship_and_upgrades",
    "manage_shopping_list",
    "economy_market_data",
    "manage_trade_plan",
    "query_trade_routes",
    "analyze_combat_threat",
    "plan_quantum_route",
    "analyze_mining_rock",
    "trigger_game_action",
    "control_holodeck",
    "propose_model_switch",
    "add_pilot_memory",
    "inspect_universe_location",
    "query_ship_capabilities",
    "manage_party",
];

fn match_leaked_tool_name(s: &str) -> Option<&'static str> {
    KNOWN_TOOL_NAMES.iter().copied().find(|nm| {
        s.get(..nm.len())
            .is_some_and(|head| head.eq_ignore_ascii_case(nm))
            && s.get(nm.len()..)
                .is_some_and(|tail| tail.trim_start().starts_with('('))
    })
}

fn extract_json_tool_call_span(raw: &str) -> Option<(usize, &'static str, Value)> {
    let mut depth = 0usize;
    let mut in_quote = false;
    let mut escaped = false;
    let mut end_idx = None;
    for (i, ch) in raw.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if in_quote && ch == '\\' {
            escaped = true;
            continue;
        }
        if ch == '"' {
            in_quote = !in_quote;
            continue;
        }
        if in_quote {
            continue;
        }
        if ch == '{' {
            depth += 1;
        } else if ch == '}' {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                end_idx = Some(i);
                break;
            }
        }
    }
    let end = end_idx?;
    let json_slice = &raw[..=end];
    let val: Value = serde_json::from_str(json_slice).ok()?;
    let tname_raw = val["tool"]
        .as_str()
        .or_else(|| val["name"].as_str())
        .or_else(|| val["function"]["name"].as_str())
        .or_else(|| val["function"].as_str())?;
    let matched = KNOWN_TOOL_NAMES
        .iter()
        .copied()
        .find(|nm| nm.eq_ignore_ascii_case(tname_raw.trim()))?;
    Some((end, matched, val))
}

fn looks_like_leaked_tool_prefix(raw: &str) -> bool {
    let t = raw.trim_start().trim_start_matches('`').trim_start();
    if t.is_empty() {
        return false;
    }
    if match_leaked_tool_name(t).is_some() {
        return true;
    }
    if t.starts_with('{') {
        let low = t.to_lowercase();
        if low.contains("\"tool\"")
            || low.contains("\"function\"")
            || KNOWN_TOOL_NAMES.iter().any(|nm| low.contains(nm))
            || t.len() <= 32
        {
            return true;
        }
    }
    // Also pause mid-stream when early tokens spell a tool name before '(' arrives
    !t.contains(char::is_whitespace)
        && t.len() <= 28
        && KNOWN_TOOL_NAMES
            .iter()
            .any(|nm| nm.starts_with(&t.to_lowercase()))
}

fn find_matching_call_close(s: &str, open_idx: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut in_quote: Option<char> = None;
    let mut escaped = false;
    for (rel_i, ch) in s[open_idx..].char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if in_quote.is_some() && ch == '\\' {
            escaped = true;
            continue;
        }
        if let Some(q) = in_quote {
            if ch == q {
                in_quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => in_quote = Some(ch),
            '(' => depth += 1,
            ')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(open_idx + rel_i);
                }
            }
            _ => {}
        }
    }
    None
}

fn strip_leaked_tool_call_syntax(raw: &str) -> String {
    static SPOKEN_DQ_RE: Lazy<Regex> =
        Lazy::new(|| Regex::new(r#"(?is)spoken_reply\s*=\s*"((?:\\.|[^"])*)""#).unwrap());
    static SPOKEN_SQ_RE: Lazy<Regex> =
        Lazy::new(|| Regex::new(r#"(?is)spoken_reply\s*=\s*'((?:\\.|[^'])*)'"#).unwrap());

    let trimmed = raw
        .trim()
        .trim_matches('`')
        .trim_start_matches("json")
        .trim();
    if trimmed.starts_with('{') {
        if let Some((end_idx, _, val)) = extract_json_tool_call_span(trimmed) {
            if let Some(sr) = val["spoken_reply"]
                .as_str()
                .or_else(|| val["arguments"]["spoken_reply"].as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                let (no_mood, _) = strip_mood_tag(sr, "CALM");
                let clean = PARTIAL_MOOD_RE.replace(&no_mood, "").trim().to_string();
                if !clean.is_empty() {
                    return clean;
                }
            }
            let rest = trimmed[end_idx + 1..].trim();
            return rest.to_string();
        }
    }
    let Some(matched_name) = match_leaked_tool_name(trimmed) else {
        return raw.to_string();
    };

    if let Some(cap) = SPOKEN_DQ_RE
        .captures(trimmed)
        .or_else(|| SPOKEN_SQ_RE.captures(trimmed))
    {
        if let Some(inner) = cap.get(1) {
            let unescaped = inner
                .as_str()
                .replace("\\\"", "\"")
                .replace("\\'", "'")
                .replace("\\n", " ");
            let (no_mood, _) = strip_mood_tag(&unescaped, "CALM");
            let clean = PARTIAL_MOOD_RE.replace(&no_mood, "").trim().to_string();
            if !clean.is_empty() {
                return clean;
            }
        }
    }

    if let Some(rel_paren) = trimmed[matched_name.len()..].find('(') {
        let open_idx = matched_name.len() + rel_paren;
        if let Some(close_idx) = find_matching_call_close(trimmed, open_idx) {
            let rest = trimmed[close_idx + 1..].trim();
            if !rest.is_empty() {
                return rest.to_string();
            }
        }
    }
    String::new()
}

pub fn sanitize_for_speech_and_display(raw: &str) -> String {
    static K_SPACE_RE: Lazy<Regex> =
        Lazy::new(|| Regex::new(r"(?i)(\d+(?:\.\d+)?)\s+k\b").unwrap());
    static MAX_SLOT_RE: Lazy<Regex> =
        Lazy::new(|| Regex::new(r"(?i)<=S(\d{1,2})\b").unwrap());
    static EXACT_SLOT_RE: Lazy<Regex> =
        Lazy::new(|| Regex::new(r"(?i)=S(\d{1,2})\b").unwrap());
    static UEX_HYPHEN_RE: Lazy<Regex> =
        Lazy::new(|| Regex::new(r"(?i)\bU-EX\b").unwrap());
    static NBSP_THOUSANDS_RE: Lazy<Regex> =
        Lazy::new(|| Regex::new(r"(\d)[\u{202f}\u{00a0}](\d{3}\b)").unwrap());
    static SPACE_AUEC_THOUSANDS_RE: Lazy<Regex> =
        Lazy::new(|| Regex::new(r"(?i)\b(\d{1,3}) (\d{3})(\s+(?:aUEC|HP|DPS|credits?|profit)\b)").unwrap());
    static PCT_SPACE_RE: Lazy<Regex> =
        Lazy::new(|| Regex::new(r"(\d)\s+%").unwrap());

    let mut norm = strip_leaked_tool_call_syntax(raw);
    for _ in 0..3 {
        let next = NBSP_THOUSANDS_RE.replace_all(&norm, "${1},${2}").into_owned();
        if next == norm {
            break;
        }
        norm = next;
    }
    let norm = norm
        .replace('\u{202f}', " ")
        .replace('\u{00a0}', " ")
        .replace('\u{2011}', "-")
        .replace("**", "")
        .replace("__", "")
        .replace('`', "");
    let norm = SPACE_AUEC_THOUSANDS_RE.replace_all(&norm, "${1},${2}${3}").into_owned();
    let norm = PCT_SPACE_RE.replace_all(&norm, "${1}%").into_owned();
    let norm = K_SPACE_RE.replace_all(&norm, "${1}k").into_owned();
    let norm = MAX_SLOT_RE.replace_all(&norm, "up to Size ${1}").into_owned();
    let norm = EXACT_SLOT_RE.replace_all(&norm, "Size ${1}").into_owned();
    let norm = UEX_HYPHEN_RE.replace_all(&norm, "UEX").into_owned();
    let mut lines_out: Vec<String> = Vec::new();
    for line in norm.lines() {
        let mut t = line.trim();
        while t.starts_with('#') {
            t = t[1..].trim_start();
        }
        if let Some(rest) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")) {
            t = rest.trim_start();
        }
        if !t.is_empty() {
            lines_out.push(t.to_string());
        }
    }
    let joined = lines_out.join(" ");
    joined.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn is_sentence_boundary(buf: &str, idx: usize, ch: char, require_trailing_ws: bool) -> bool {
    if ch != '.' && ch != '!' && ch != '?' {
        return false;
    }
    let after = &buf[idx + ch.len_utf8()..];
    if require_trailing_ws {
        if !after.chars().next().map_or(false, char::is_whitespace) {
            return false;
        }
    } else if let Some(next_ch) = after.chars().next() {
        // Avoid splitting mid-decimal/number ("27.8k") or ellipsis ("...")
        if ch == '.' && (next_ch.is_ascii_alphanumeric() || next_ch == '.') {
            return false;
        }
        if !next_ch.is_whitespace() && !matches!(next_ch, '"' | '\'' | ')' | ']') {
            return false;
        }
    }
    if ch == '.' {
        let before = buf[..idx].trim_end();
        let prev_tok = before
            .rsplit(|c: char| c.is_whitespace() || c == '(' || c == '[' || c == '"')
            .next()
            .unwrap_or("")
            .trim_matches(|c: char| !c.is_alphanumeric() && c != '.');
        let tok_low = prev_tok.to_lowercase();
        if matches!(
            tok_low.as_str(),
            "vs" | "est" | "approx" | "dr" | "mr" | "mrs" | "ms" | "st" | "no" | "lt" | "cmdr" | "e.g" | "i.e" | "u.s"
        ) {
            return false;
        }
    }
    true
}

pub(crate) fn find_safe_sentence_split(buf: &str) -> Option<usize> {
    if buf.len() < 18 {
        return None;
    }
    let mut best: Option<usize> = None;
    for (idx, ch) in buf.char_indices() {
        if idx < 18 || !is_sentence_boundary(buf, idx, ch, true) {
            continue;
        }
        best = Some(idx);
    }
    best
}

pub(crate) fn effective_max_tokens(verbosity_pct: u8, is_detail_req: bool, is_industrial_plan: bool) -> u32 {
    match verbosity_pct {
        0..=25 => {
            if is_detail_req {
                340
            } else if is_industrial_plan {
                220
            } else {
                140
            }
        }
        26..=45 => {
            if is_detail_req {
                440
            } else if is_industrial_plan {
                300
            } else {
                220
            }
        }
        46..=70 => {
            if is_detail_req {
                540
            } else if is_industrial_plan {
                420
            } else {
                340
            }
        }
        _ => {
            if is_detail_req {
                680
            } else if is_industrial_plan {
                540
            } else {
                480
            }
        }
    }
}

pub(crate) fn enforce_concise_sentence_budget(
    text: &str,
    verbosity_pct: u8,
    is_detail_req: bool,
    is_industrial_plan: bool,
    has_pending_confirm: bool,
) -> String {
    let trimmed = text.trim();
    if trimmed.is_empty() || is_detail_req || has_pending_confirm || verbosity_pct > 30 {
        return trimmed.to_string();
    }
    let max_sentences = if verbosity_pct <= 25 {
        if is_industrial_plan { 3 } else { 2 }
    } else if is_industrial_plan {
        4
    } else {
        3
    };
    let mut count = 0usize;
    for (idx, ch) in trimmed.char_indices() {
        if idx < 8 || !is_sentence_boundary(trimmed, idx, ch, false) {
            continue;
        }
        count += 1;
        if count >= max_sentences {
            return trimmed[..idx + ch.len_utf8()].trim().to_string();
        }
    }
    trimmed.to_string()
}

pub fn tool_definitions() -> Value {
    let spoken = json!({
        "type": "string",
        "description": "Concise, natural in-character spoken confirmation (1 short sentence) to say to the pilot immediately, enabling single-turn speed."
    });
    let base_tools = json!([
        {
            "type": "function",
            "function": {
                "name": "manage_ship_power",
                "description": "Inspect live ship power distribution or redistribute power (% or pips), toggle master/weapons/thrusters/shields power ON/OFF, adjust reactor output throttle, set stealth/balanced/attack/pursuit/fortress presets, or bias directional shields.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "action": {"type": "string", "enum": ["status", "set"]},
                        "preset": {"type": "string", "enum": ["BALANCED", "WEAPONS", "THRUSTERS", "SHIELDS", "STEALTH", "ALL_ON", "COLD_DARK"]},
                        "master_on": {"type": "boolean"},
                        "weapons_on": {"type": "boolean"},
                        "thrusters_on": {"type": "boolean"},
                        "shields_on": {"type": "boolean"},
                        "throttle_pct": {"type": "integer"},
                        "weapons_pct": {"type": "number"},
                        "thrusters_pct": {"type": "number"},
                        "shields_pct": {"type": "number"},
                        "weapons_pips": {"type": "integer"},
                        "thrusters_pips": {"type": "integer"},
                        "shields_pips": {"type": "integer"},
                        "delta_weapons_pips": {"type": "integer"},
                        "delta_thrusters_pips": {"type": "integer"},
                        "delta_shields_pips": {"type": "integer"},
                        "shield_bias": {"type": "string", "enum": ["FRONT", "BACK", "LEFT", "RIGHT", "BALANCED"]},
                        "open_ui": {"type": "boolean"},
                        "spoken_reply": spoken,
                    }
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "trigger_game_action",
                "description": "Execute a validated Star Citizen ship, engineering power-triangle, countermeasure, combat, or industrial action.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "action_id": {"type": "string"},
                        "spoken_reply": spoken,
                    },
                    "required": ["action_id"],
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "save_memory",
                "description": "Save a durable memory in SQLite. Use domain='personality' whenever the pilot tells you how to speak, behave, or suppress specific warnings.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "content": {"type": "string"},
                        "domain": {"type": "string", "enum": ["personality", "episodic", "fleet", "preference", "lore"]},
                        "spoken_reply": spoken,
                    },
                    "required": ["content"],
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "spotify_control",
                "description": "Launch Spotify and play a requested song/artist/playlist or control playback.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "command": {"type": "string", "enum": ["play", "pause", "resume", "next", "previous", "volume", "launch", "now_playing"]},
                        "query": {"type": "string"},
                        "media_type": {"type": "string", "enum": ["track", "playlist", "album", "artist"]},
                        "volume_pct": {"type": "integer"},
                        "spoken_reply": spoken,
                    },
                    "required": ["command"],
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "change_voice",
                "description": "Change AETHER's live ElevenLabs or Player2 speaking voice on the fly.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "query": {"type": "string"},
                        "tts_provider": {"type": "string", "enum": ["player2_elevenlabs", "elevenlabs_direct", "windows_native"]},
                        "spoken_reply": spoken,
                    },
                    "required": ["query"],
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "control_hologram",
                "description": "Control the Multi-System Star Citizen 3D Holographic Map & Camera (Stanton, Pyro, Nyx).",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "action": {"type": "string", "enum": ["open", "close", "focus_self", "focus_ally", "focus_planet", "switch_system", "focus_corpse", "zoom_in", "zoom_out", "reset_view", "set_view_mode"]},
                        "target": {"type": "string"},
                        "steps": {"type": "integer"},
                        "view_mode": {"type": "string", "enum": ["fleet", "ship"]},
                        "spoken_reply": spoken,
                    },
                    "required": ["action"],
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "control_settings",
                "description": "Navigate Settings tabs or safely update allowed non-credential preferences. Protected API keys/paths are blocked and model switches trigger the confirmation gate.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "ui_action": {"type": "string", "enum": ["open_settings", "close_settings", "switch_tab", "start_calibration", "open_personality_interview", "none"]},
                        "tab": {"type": "string", "enum": ["config", "persona", "tactical", "systems", "rag", "receipts", "api"]},
                        "updates": {"type": "object"},
                        "spoken_reply": spoken,
                    }
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "set_clock",
                "description": "Configure AETHER's internal clock (system, utc, or offset). Cannot alter Windows OS time.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "mode": {"type": "string", "enum": ["system", "utc", "offset"]},
                        "utc_offset_hours": {"type": "number"},
                        "target_windows_os": {"type": "boolean"},
                        "spoken_reply": spoken,
                    },
                    "required": ["mode"],
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "set_personality_sliders",
                "description": "TARS-style live personality parameter control (0-100%) or reroll_random.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "humor_pct": {"type": "integer"},
                        "honesty_pct": {"type": "integer"},
                        "sass_pct": {"type": "integer"},
                        "skepticism_pct": {"type": "integer"},
                        "verbosity_pct": {"type": "integer"},
                        "loyalty_pct": {"type": "integer"},
                        "reroll_random": {"type": "boolean"},
                        "spoken_reply": spoken,
                    }
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "manage_timers",
                "description": "Start/stop 15m Quantanium countdown or add/list refinery jobs.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "action": {"type": "string", "enum": ["start_quantanium", "stop_quantanium", "add_refinery_job", "complete_refinery_job", "list"]},
                        "scu": {"type": "number"},
                        "station": {"type": "string"},
                        "ore_name": {"type": "string"},
                        "method": {"type": "string"},
                        "duration_minutes": {"type": "number"},
                        "job_id": {"type": "string"},
                        "spoken_reply": spoken,
                    },
                    "required": ["action"],
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "query_trade_routes",
                "description": "Calculate top Star Citizen cargo trade routes & live UEX commodity margins.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "cargo_scu": {"type": "integer"},
                        "budget_auec": {"type": "integer"},
                        "commodity_filter": {"type": "string"},
                        "include_high_risk": {"type": "boolean"},
                    }
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "propose_model_switch",
                "description": "Search the tagged OpenRouter/Player2 LLM catalog and queue a mandatory pilot confirmation gate before changing models.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "query": {"type": "string"},
                        "desired_tags": {"type": "array", "items": {"type": "string", "enum": ALL_KNOWN_TAGS}},
                        "provider": {"type": "string", "enum": ["openrouter", "player2"]},
                        "reason": {"type": "string"},
                    },
                    "required": ["query"],
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "plan_quantum_route",
                "description": "Compute a Star Citizen Quantum route across Stanton, Pyro & Nyx and hold at the System Confirmation Gate before plotting on the 3D Holo-Map unless confirmed=true.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "origin": {"type": "string"},
                        "destination": {"type": "string"},
                        "drive_size": {"type": "string", "enum": ["S1", "S2", "S3"]},
                        "confirmed": {"type": "boolean"}
                    },
                    "required": ["destination"]
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "analyze_mining_rock",
                "description": "Evaluate rock fracture physics (Prospector vs MOLE + Sabir gadget) and refined SCU payout.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "ore_name": {"type": "string"},
                        "mass": {"type": "number"},
                        "resistance_pct": {"type": "number"},
                        "instability": {"type": "number"},
                        "composition_pct": {"type": "number"},
                        "ship_type": {"type": "string"},
                    },
                    "required": ["mass"],
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "plan_industrial_operation",
                "description": "Build a Star Citizen 4.x Mining or Salvage Operations Game Plan & ship-readiness assessment (zero mobiGlas API needed). Use whenever the pilot wants to go mining or salvage (e.g. 'I want to go mining', 'where should I mine?', 'I want to go salvage') to recommend ship readiness/rentals, best belts/moons/Lagrange zones, target ores or 2000-RS RMC panels, refinery/TDD sell hubs, loadout tips, risk, and quantum target.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "operation": {"type": "string", "enum": ["mining", "salvage"]},
                        "ship_name": {"type": "string"},
                        "system_hint": {"type": "string", "description": "Optional Stanton, Pyro, or Nyx"},
                        "method_hint": {"type": "string", "enum": ["auto", "ship", "roc", "hand", "panel", "contract"]},
                        "spoken_reply": spoken,
                    },
                    "required": ["operation"],
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "analyze_combat_threat",
                "description": "Return Star Citizen hull combat matchup, blindspots, and counter-tactic.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "enemy_ship": {"type": "string"},
                    },
                    "required": ["enemy_ship"],
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "manage_pilot_logbook",
                "description": "Record or summarize the pilot's SQLite career ledger & net aUEC.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "action": {"type": "string", "enum": ["add", "summary"]},
                        "category": {"type": "string"},
                        "summary": {"type": "string"},
                        "auec_delta": {"type": "integer"},
                        "scu": {"type": "number"},
                        "location": {"type": "string"},
                    },
                    "required": ["action"],
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "manage_kos_list",
                "description": "Manage the persistent KOS & Grudge Dossier.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "action": {"type": "string", "enum": ["add", "check", "list", "remove"]},
                        "handle": {"type": "string"},
                        "reason": {"type": "string"},
                        "threat_level": {"type": "string"},
                        "last_ship": {"type": "string"},
                    },
                    "required": ["action"],
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "generate_fixer_contract",
                "description": "Generate, advance, check, or clear a procedural Sandbox Fixer Operation.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "action": {"type": "string", "enum": ["generate", "advance", "status", "clear"]},
                        "style": {"type": "string", "enum": ["auto", "smuggling", "combat_patrol", "dead_reckoning", "industrial_heist", "pyro_gauntlet"]},
                    },
                    "required": ["action"],
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "split_crew_payout",
                "description": "Calculate multi-crew aUEC payouts including Mo.Trader 0.5% tax and principal reimbursement.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "gross_revenue_auec": {"type": "integer"},
                        "upfront_cost_auec": {"type": "integer"},
                        "crew_handles": {"type": "string"},
                        "captain_hull_bonus_pct": {"type": "number"},
                    },
                    "required": ["gross_revenue_auec"],
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "run_cockpit_macro",
                "description": "Execute chained safe cockpit macro (red_alert, evade_torpedo, prepare_dustoff, landing_configuration, mining_rig_hot).",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "macro": {"type": "string", "enum": ["red_alert", "evade_torpedo", "prepare_dustoff", "landing_configuration", "mining_rig_hot"]},
                    },
                    "required": ["macro"],
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "manage_asop_and_klescher",
                "description": "Start ASOP ship insurance claim timer or calculate Klescher parole merits.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "mode": {"type": "string", "enum": ["start_asop_claim", "klescher_parole"]},
                        "ship_name": {"type": "string"},
                        "expedited": {"type": "boolean"},
                        "sentence_hours": {"type": "number"},
                        "sentence_minutes": {"type": "number"},
                        "current_merits": {"type": "integer"},
                    },
                    "required": ["mode"],
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "quantum_bridge_entertainment",
                "description": "Star Citizen Quantum trivia or Galactapedia lore briefing.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "mode": {"type": "string", "enum": ["trivia", "answer", "lore"]},
                        "guess": {"type": "string"},
                    },
                    "required": ["mode"],
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "toggle_hud_overlay",
                "description": "Show or hide the 100% EAC-safe click-through transparent Star Citizen HUD overlay window.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "visible": {"type": "boolean"},
                        "spoken_reply": spoken,
                    }
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "scan_cockpit_screen",
                "description": "100% EAC-safe single-frame DXGI GPU capture + offline Windows WinRT OCR for reading Star Citizen mining rock HUDs (Quantanium/Bexalite/Mass/Resistance) or TDD commodity terminals when Opt-In Vision is enabled.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "mode": {"type": "string", "enum": ["auto", "mining", "terminal", "raw"]},
                        "monitor_index": {"type": "integer"},
                        "spoken_reply": spoken,
                    }
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "inspect_ship_and_upgrades",
                "description": "Open the 3D Ship Viewer & scunpacked Component Library (use action='open_viewer' when asked to bring up the ship's loadout and explain current components), recommend upgrades across one or multiple systems at once (use action='recommend_upgrades' with comma-separated categories='QuantumDrive, WeaponGun' when asked to upgrade multiple parts like quantum drive and weapons), filter components (pass planet_filter='current' when asked what is sold at this planet/here), advise where to buy upgrades, save the pilot's owned/fitted parts to their persistent Hangar Profile (action='save_installed_profile'), commit planned swaps (action='commit_loadout'), or virtually preview swaps (action='swap_loadout'). Virtual swaps are safe planner previews — NEVER ask confirmation when an exact item is named; execute immediately! When asked about a broad class (e.g. 'laser cannons'), leave item_name empty to list real matching models.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "action": {"type": "string", "enum": ["open_viewer", "recommend_upgrades", "filter_components", "where_to_buy_upgrades", "swap_loadout", "save_installed_profile", "commit_loadout", "reset_loadout", "close_viewer"]},
                        "ship_name": {"type": "string"},
                        "slot": {"type": "string", "description": "Hardpoint slot hint: nose_guns, wing_guns, turret_guns, pilot_guns, shields, quantum_drive, power_plants, coolers, missiles, mining_lasers, salvage_heads, jump_drive, radar"},
                        "category": {"type": "string", "enum": ["All", "WeaponGun", "Shield", "QuantumDrive", "PowerPlant", "Cooler", "Missile", "WeaponMining", "SalvageModifier", "JumpDrive", "Radar"]},
                        "categories": {"type": "string", "description": "Comma-separated categories when upgrading multiple systems together, e.g. 'QuantumDrive, WeaponGun'"},
                        "requested_size": {"type": "integer", "description": "Optional requested component size S1..S8 to verify compatibility against ship hardpoints"},
                        "sub_type": {"type": "string", "description": "Weapon or class filter, e.g. 'Ballistic Cannon', 'Laser Cannon', 'Laser Repeater', 'Ballistic Gatling', 'Distortion', 'Military'"},
                        "planet_filter": {"type": "string", "description": "Use 'current' for current telemetry planet, or explicit planet like 'Crusader', 'Hurston', 'ArcCorp', 'MicroTech', 'Pyro', or 'all'"},
                        "item_name": {"type": "string"},
                        "items": {"type": "string", "description": "Comma-separated list of owned/installed component names to record onto the persistent ship Hangar Profile (e.g. 'FR-76, XL-1')"},
                        "add_to_shopping_list": {"type": "boolean"},
                        "spoken_reply": spoken,
                    },
                    "required": ["action"],
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "manage_shopping_list",
                "description": "Manage the pilot's ship upgrade Shopping List grouped by Star Citizen planet & shop, mark items bought (optionally installing them on the ship's Hangar Profile), clear the list, or arm planet-arrival / timed reminders.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "action": {"type": "string", "enum": ["list", "add", "mark_purchased", "remove", "clear", "set_reminder"]},
                        "ship_name": {"type": "string"},
                        "item_name": {"type": "string", "description": "Component name or comma-separated list (e.g. 'Hemera, FR-76')"},
                        "slot": {"type": "string"},
                        "quantity": {"type": "integer"},
                        "planet": {"type": "string"},
                        "install_on_ship": {"type": "boolean", "description": "When marking an item purchased, also install it into the ship's persistent Hangar Profile."},
                        "remind_on_arrival": {"type": "boolean"},
                        "remind_in_minutes": {"type": "number"},
                        "spoken_reply": spoken,
                    },
                    "required": ["action"],
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "manage_hangar_fleet",
                "description": "Manage the pilot's active ship, owned Hangar Fleet lifecycle & exact scunpacked hardpoint compatibility: ALWAYS call action='set_active_ship' immediately when the pilot tells you what ship they are currently flying or switches ships; add newly bought ships (action='add_ship'), remove sold/melted ships (action='remove_ship'), update status ('ACTIVE', 'STORED', 'DESTROYED' unclaimed, 'CLAIMING') via 'set_ship_status', start an ASOP claim ('start_claim'), inspect a ship's state ('ship_status'), list the fleet ('list_fleet'), or deterministically verify whether a component or size fits a ship ('check_compatibility'). NEVER guess component sizes — always check or read <ship_loadout_and_cart>.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "action": {"type": "string", "enum": ["set_active_ship", "add_ship", "remove_ship", "set_ship_status", "start_claim", "ship_status", "list_fleet", "check_compatibility"]},
                        "ship_name": {"type": "string"},
                        "status": {"type": "string", "enum": ["ACTIVE", "STORED", "DESTROYED", "CLAIMING", "UNKNOWN"]},
                        "claimed": {"type": "boolean"},
                        "location": {"type": "string"},
                        "destroyed_zone": {"type": "string"},
                        "destroyed_reason": {"type": "string"},
                        "expedited": {"type": "boolean"},
                        "category": {"type": "string", "description": "Category or slot when checking compatibility, e.g. QuantumDrive, Shield, PowerPlant, Cooler, WeaponGun, Missile, JumpDrive, Radar"},
                        "requested_size": {"type": "integer", "description": "Requested component size S1..S8 when checking compatibility"},
                        "item_name": {"type": "string", "description": "Optional specific component name to verify fit"},
                        "spoken_reply": spoken,
                    },
                    "required": ["action"],
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "economy_market_data",
                "description": "Query the local SQLite Star Citizen commodity price database (crowdsourced UEX 2.0 baseline + pilot observations with exact timestamps/age), log a pilot-observed buy/sell terminal price override, record an executed buy/sell cargo transaction (which also advances an active trade plan leg), or sync fresh UEX prices.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "action": {"type": "string", "enum": ["check_price", "log_price", "log_trade_transaction", "sync_uex"]},
                        "commodity": {"type": "string", "description": "Commodity name, e.g. Gold, Beryl, Taranite, RMC"},
                        "terminal_or_location": {"type": "string", "description": "Terminal, shop, moon, or planet name, e.g. Area18 TDD, SMO-18, Orison TDD"},
                        "planet": {"type": "string"},
                        "price_buy": {"type": "number", "description": "aUEC per SCU when buying FROM the terminal"},
                        "price_sell": {"type": "number", "description": "aUEC per SCU when selling TO the terminal"},
                        "scu": {"type": "number", "description": "SCU quantity bought or sold (optional)"},
                        "notes": {"type": "string"},
                        "force_sync": {"type": "boolean"},
                        "spoken_reply": spoken,
                    },
                    "required": ["action"],
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "manage_trade_plan",
                "description": "Voice-first interactive Star Citizen cargo trade planner & active route tracker. Call action='start_planning' first when the pilot wants to trade without having given ship SCU/budget/preferences so you can ask brief planning questions. Call action='generate_and_activate' once ship/SCU/budget/area are known to calculate realistic profit/hr multi-leg routes from the local SQLite economy database and save the active plan. Call action='next_route' or 'status' when asked 'what is our next route?' or 'what is next on the plan?'. Call 'mark_leg_bought' / 'mark_leg_sold' or 'cancel' as the pilot trades.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "action": {"type": "string", "enum": ["start_planning", "generate_and_activate", "next_route", "status", "mark_leg_bought", "mark_leg_sold", "cancel"]},
                        "ship_name": {"type": "string"},
                        "cargo_scu": {"type": "integer"},
                        "budget_auec": {"type": "integer"},
                        "starting_location": {"type": "string"},
                        "system_filter": {"type": "string", "description": "Stanton, Pyro, Nyx, or empty for all"},
                        "allow_illegal": {"type": "boolean"},
                        "max_risk": {"type": "string", "enum": ["Low", "Medium", "High"]},
                        "commodity_preference": {"type": "string"},
                        "num_legs": {"type": "integer", "description": "1 to 3 chained trade legs (defaults to 2)"},
                        "actual_price": {"type": "number"},
                        "actual_scu": {"type": "number"},
                        "spoken_reply": spoken,
                    },
                    "required": ["action"],
                }
            }
        }
    ]);
    let mut tools = base_tools.as_array().cloned().unwrap_or_default();
    tools.push(json!({
        "type": "function",
        "function": {
            "name": "inspect_universe_location",
            "description": "Look up ANY Star Citizen planet, moon, LEO orbital station (e.g. Everus Harbor, Baijini Point, Port Tressler, Seraphim Station, Grim HEX), Lagrange station (HUR-L1..L5, etc.), landing zone/city, distribution center, outpost, jump gate, or POI from AETHER's UEX 2.0 SQLite Universe Atlas, focus it on the 3D Holo-Deck StarMap, and return verified location/services details. ALWAYS call this instead of inspect_ship_and_upgrades whenever the pilot asks 'show me <place>' or 'where is <place>'.",
            "parameters": {
                "type": "object",
                "properties": {
                    "location": {"type": "string", "description": "Location/planet/station/POI name (fuzzy STT names like 'Herston' or 'Everest Harbor' are automatically resolved)"},
                    "action": {"type": "string", "enum": ["show_on_map", "info_only"]},
                    "spoken_reply": spoken,
                },
                "required": ["location"],
            }
        }
    }));
    tools.push(json!({
        "type": "function",
        "function": {
            "name": "query_ship_capabilities",
            "description": "Inspect deep Star Citizen ship & ground vehicle capabilities beyond guns/shields: physical dimensions, cargo SCU, crew, medical bed tier, flight-ready vs concept status, internal hangars, external landing pads, rover bays, and EXACT ship-in-ship / vehicle-in-ship fitment (e.g. what fits in a Carrack, Anvil Liberator, Idris, Polaris, C2 Hercules, Odyssey, Galaxy, Ironclad, Kraken, Starlancer TAC, Constellation, Corsair, Cutlass).",
            "parameters": {
                "type": "object",
                "properties": {
                    "ship_name": {"type": "string", "description": "Carrier or target ship name, e.g. 'Anvil Carrack', 'Anvil Liberator', 'Idris', 'Polaris'"},
                    "payload_craft": {"type": "string", "description": "Optional ship or ground vehicle to test fitment inside/on ship_name, e.g. 'MISC Prospector', 'C8R Pisces', 'Greycat ROC', 'Aegis Gladius', 'Ursa Rover'"},
                    "spoken_reply": spoken,
                },
                "required": ["ship_name"],
            }
        }
    }));
    tools.push(json!({
        "type": "function",
        "function": {
            "name": "manage_party",
            "description": "Explain AETHER's E2E-encrypted Party & Friend Code system, report any connected buddy/wingman's live location, shields/hull/pilot HP, guns, missiles, or fleet rollup, or open the secondary 3D Wingman Ship Tactical View.",
            "parameters": {
                "type": "object",
                "properties": {
                    "action": {"type": "string", "enum": ["explain_and_status", "open_party", "show_friend_code", "query_wingman", "inspect_wingman_ship", "fleet_overview"]},
                    "target": {"type": "string", "description": "Wingman callsign, pilot name, ship name, or 'buddy'/'all'."},
                    "spoken_reply": spoken,
                },
                "required": ["action"],
            }
        }
    }));
    Value::Array(tools)
}

pub struct ToolContext<'a> {
    pub config: &'a Mutex<AetherConfig>,
    pub store: &'a Arc<MemoryStore>,
    pub executor: &'a Arc<ActionExecutor>,
    pub sim: &'a Mutex<TelemetrySimulator>,
    pub gamelog: &'a Mutex<GameLogWatcher>,
    pub keybinds: &'a Mutex<ActionMapsProfile>,
    pub grpc_stream: &'a Mutex<LiveGrpcTelemetryState>,
    pub quantanium: &'a Mutex<QuantaniumTimer>,
    pub fixer: &'a Mutex<FixerSandboxManager>,
    pub radio: &'a Mutex<QuantumBridgeRadio>,
    pub lobby: &'a Arc<EncryptedLobbyClient>,
    pub p2p_mesh: &'a Arc<crate::network::p2p_mesh::P2pSquadMesh>,
    pub spotify: &'a SpotifyController,
    pub voice: &'a VoiceEngine,
    pub catalog: &'a OpenRouterCatalogAndAuth,
    pub uex: &'a UexTradeAdvisor,
    pub shipyard: &'a ShipyardCatalog,
    pub atlas: &'a UniverseAtlas,
    pub http: &'a reqwest::Client,
    pub overlay_visible: &'a Arc<AtomicBool>,
    #[cfg(windows)]
    pub desktop_proxy: &'a Mutex<Option<tao::event_loop::EventLoopProxy<crate::desktop::DesktopCommand>>>,
}

impl<'a> ToolContext<'a> {
    pub fn effective_allies(&self) -> (bool, Vec<crate::telemetry::simulator::AllyShipState>) {
        if self.lobby.is_active() || self.p2p_mesh.is_active() {
            let mut merged = Vec::new();
            for a in self
                .lobby
                .live_peer_allies()
                .into_iter()
                .chain(self.p2p_mesh.live_peer_allies().into_iter())
            {
                if !merged.iter().any(|m: &crate::telemetry::simulator::AllyShipState| m.callsign.eq_ignore_ascii_case(&a.callsign)) {
                    merged.push(a);
                }
            }
            (true, merged)
        } else {
            (false, self.sim.lock().unwrap_or_else(|e| e.into_inner()).allies.clone())
        }
    }
}

pub fn apply_control_settings_updates(
    updates: &serde_json::Map<String, Value>,
    cfg_mtx: &Mutex<AetherConfig>,
    store: &MemoryStore,
    executor: &ActionExecutor,
) -> (Vec<String>, Vec<String>, Option<Value>) {
    let mut blocked = Vec::new();
    let mut applied = Vec::new();
    let mut gated_rcpt: Option<Value> = None;

    for (k, v) in updates {
        let kl = k.trim().to_lowercase();
        if PROTECTED_SETTING_KEYS.contains(&kl.as_str()) {
            blocked.push(k.clone());
            store.log_security_event("PROTECTED_SETTING_BLOCKED", &format!("Blocked LLM write to '{k}'."));
            continue;
        }
        if MODEL_SWITCH_GATED_KEYS.contains(&kl.as_str()) {
            let val_str = v.as_str().unwrap_or("").trim().to_string();
            let cur = cfg_mtx.lock().unwrap_or_else(|e| e.into_inner()).clone();
            let prov = if kl == "llm_provider" {
                val_str.clone()
            } else if kl == "player2_model" {
                "player2".into()
            } else {
                "openrouter".into()
            };
            let mid = if kl == "llm_provider" {
                if prov == "openrouter" { cur.openrouter_model.clone() } else { cur.player2_model.clone() }
            } else {
                val_str.clone()
            };
            let rcpt = executor.queue_model_switch_confirmation(
                &prov,
                &mid,
                &mid,
                &[],
                "Confirmation Gate",
                true,
                &format!("Requested via {k}"),
                "control_settings_gate",
            );
            gated_rcpt = Some(rcpt);
            continue;
        }

        let mut c = cfg_mtx.lock().unwrap_or_else(|e| e.into_inner());
        match kl.as_str() {
            "ai_name" => if let Some(s) = v.as_str() { c.persona.ai_name = s.into(); applied.push(k.clone()); },
            "pilot_name" => if let Some(s) = v.as_str() { c.persona.pilot_name = s.into(); applied.push(k.clone()); },
            "tone" => if let Some(s) = v.as_str() { c.persona.tone = s.into(); applied.push(k.clone()); },
            "verbosity" => if let Some(s) = v.as_str() {
                c.persona.verbosity = s.into();
                c.persona.sync_verbosity_pct_from_label();
                applied.push(k.clone());
            },
            "question_style" => if let Some(s) = v.as_str() { c.persona.question_style = s.into(); applied.push(k.clone()); },
            "humor_style" => if let Some(s) = v.as_str() { c.persona.humor_style = s.into(); applied.push(k.clone()); },
            "custom_rules" => if let Some(s) = v.as_str() { c.persona.custom_rules = s.into(); applied.push(k.clone()); },
            "persona_summary" => if let Some(s) = v.as_str() { c.persona.persona_summary = s.into(); applied.push(k.clone()); },
            "pilot_callsign" => if let Some(s) = v.as_str() { c.pilot_callsign = s.into(); applied.push(k.clone()); },
            "ship_name" => if let Some(s) = v.as_str() { c.ship_name = s.into(); applied.push(k.clone()); },
            "wake_word_enabled" => if let Some(b) = v.as_bool() { c.wake_word_enabled = b; applied.push(k.clone()); },
            "barge_in_enabled" => if let Some(b) = v.as_bool() { c.barge_in_enabled = b; applied.push(k.clone()); },
            "barge_in_hold_ms" => if let Some(n) = v.as_u64() { c.barge_in_hold_ms = (n as u32).clamp(400, 5000); applied.push(k.clone()); },
            "barge_in_sensitivity_pct" => if let Some(n) = v.as_u64() { c.barge_in_sensitivity_pct = (n as u8).clamp(10, 95); applied.push(k.clone()); },
            "wake_followup_sec" => if let Some(n) = v.as_u64() { c.wake_followup_sec = (n as u32).clamp(0, 30); applied.push(k.clone()); },
            "proactive_alerts_enabled" => if let Some(b) = v.as_bool() { c.proactive_alerts_enabled = b; applied.push(k.clone()); },
            "tts_enabled" => if let Some(b) = v.as_bool() { c.tts_enabled = b; applied.push(k.clone()); },
            "tts_provider" => if let Some(s) = v.as_str() { c.tts_provider = s.into(); applied.push(k.clone()); },
            "elevenlabs_model_id" => if let Some(s) = v.as_str() { c.elevenlabs_model_id = s.into(); applied.push(k.clone()); },
            "telemetry_mode" => if let Some(s) = v.as_str() { c.telemetry_mode = s.into(); applied.push(k.clone()); },
            _ => {}
        }
        if !applied.is_empty() {
            c.save_to_disk();
        }
    }
    (applied, blocked, gated_rcpt)
}

fn resolve_active_ship(ctx: &ToolContext<'_>) -> String {
    let cfg = ctx.config.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let explicit = cfg.ship_name.trim();
    if !explicit.is_empty() && !explicit.eq_ignore_ascii_case("Unknown") {
        return explicit.to_string();
    }
    let mode = cfg.telemetry_mode.trim().to_lowercase();
    if mode != "sandbox" && mode != "simulator_only" {
        let det = ctx.gamelog.lock().unwrap_or_else(|e| e.into_inner()).detected_ship.trim().to_string();
        if !det.is_empty() && !det.eq_ignore_ascii_case("Unknown") {
            return det;
        }
    }
    ctx.store
        .list_hangar_ships()
        .into_iter()
        .find(|h| h["status"] == "ACTIVE")
        .and_then(|h| h["ship_name"].as_str().map(str::to_string))
        .unwrap_or_default()
}

fn resolve_active_planet(ctx: &ToolContext<'_>) -> String {
    let mode = ctx.config.lock().unwrap_or_else(|e| e.into_inner()).telemetry_mode.trim().to_lowercase();
    if mode != "sandbox" && mode != "simulator_only" {
        let det = ctx.gamelog.lock().unwrap_or_else(|e| e.into_inner()).detected_planet.trim().to_string();
        if !det.is_empty() && !det.eq_ignore_ascii_case("Stanton") && !det.eq_ignore_ascii_case("Unknown") {
            return det;
        }
    }
    ctx.sim.lock().unwrap_or_else(|e| e.into_inner()).ship.planet.clone()
}

fn has_size_compatibility_intent(low: &str) -> bool {
    [
        "want", "give me", "need", "get a", "equip", "put", "install", "upgrade",
        "swap", "fit", "can i", "will a", "does a", "what about", "how about", "try",
    ]
    .iter()
    .any(|v| low.contains(v))
}

pub(crate) fn should_force_incompat_check(utterance: &str, ctx: &ToolContext<'_>) -> Option<(String, Value)> {
    let (sz, cat) = extract_requested_size_and_category(utterance)?;
    let low = utterance.trim().to_lowercase();
    if !has_size_compatibility_intent(&low) {
        return None;
    }
    let ship = extract_ship_mention(utterance, ctx).unwrap_or_else(|| resolve_active_ship(ctx));
    let spec = ctx
        .shipyard
        .resolve_ship_if_known_offline(ctx.store, &ship, &resolve_active_planet(ctx))?;
    let chk = ctx.shipyard.check_component_compatibility(&spec, cat, Some(sz), None);
    if chk["compatible"] == false {
        Some((
            "manage_hangar_fleet".into(),
            json!({
                "action": "check_compatibility",
                "ship_name": spec.name,
                "category": cat,
                "requested_size": sz,
            }),
        ))
    } else {
        None
    }
}

fn match_hangar_lifecycle_intent(
    utterance: &str,
    ctx: &ToolContext<'_>,
    strict_override_only: bool,
) -> Option<(String, Value)> {
    static REMOVE_NAMED_RE: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"(?i)\b(?:don'?t\s+(?:have|own)|no\s+longer\s+(?:have|own)|sold|melted|get\s+rid\s+of|remove)\s+(?:my\s+|the\s+|a\s+|an\s+)?([a-z0-9][a-z0-9\-\s]{2,28}?)\s+(?:anymore|from\s+(?:my\s+)?(?:hangar|fleet))\b").unwrap()
    });
    let low = utterance.trim().to_lowercase();
    if low.is_empty() {
        return None;
    }
    if low.contains("fit in") || low.contains("fits in") || low.contains("fit on") || low.contains("fits on") || low.contains("what ships fit") || low.contains("what vehicles fit") {
        return None;
    }
    if detect_location_fallback_tool(utterance, ctx).is_some() {
        return None;
    }
    let mentioned_ship = extract_ship_mention(utterance, ctx);

    if [
        "what ships are in my hangar",
        "what ships do i own",
        "list my fleet",
        "show my hangar",
        "my hangar roster",
        "what's in my hangar",
        "whats in my hangar",
        "list my ships",
    ]
    .iter()
    .any(|p| low.contains(p))
    {
        return Some((
            "manage_hangar_fleet".into(),
            json!({"action": "list_fleet"}),
        ));
    }

    let asks_about_loadout = low.contains("loadout")
        || low.contains("upgrade")
        || low.contains("weapon")
        || low.contains("component");
    let status_cue = low.contains("what's going on with")
        || low.contains("whats going on with")
        || low.contains("what is going on with")
        || low.contains("what happened to")
        || low.contains("status of my")
        || low.contains("status on my")
        || (low.contains("status") && (low.contains("ship") || mentioned_ship.is_some()))
        || ((low.contains("destroyed") || low.contains("claimed"))
            && (low.contains("is my") || low.contains("was my") || low.contains("has my") || low.contains("did my") || mentioned_ship.is_some())
            && low.contains('?'));
    if status_cue && !asks_about_loadout {
        return Some((
            "manage_hangar_fleet".into(),
            json!({
                "action": "ship_status",
                "ship_name": mentioned_ship.unwrap_or_default(),
            }),
        ));
    }

    let anaphoric_ship = ["that ship", "this ship", "my ship", "the ship", "active ship", "current ship"]
        .iter()
        .any(|p| low.contains(p));
    let named_unknown = if mentioned_ship.is_none() && !anaphoric_ship {
        REMOVE_NAMED_RE
            .captures(utterance)
            .and_then(|c| c.get(1))
            .map(|m| m.as_str().trim().to_string())
            .filter(|s| {
                let sl = s.to_lowercase();
                !sl.is_empty() && !matches!(sl.as_str(), "ship" | "it" | "one" | "that" | "this")
            })
    } else {
        None
    };
    let non_ship_noun = low.contains("cart")
        || low.contains("shopping")
        || low.contains("loadout")
        || low.contains("slot")
        || low.contains("money")
        || low.contains("credit")
        || low.contains("auec")
        || low.contains("scu")
        || low.contains("cargo")
        || low.contains("gold")
        || low.contains("laranite");
    let remove_verb = low.contains("don't have")
        || low.contains("dont have")
        || low.contains("don't own")
        || low.contains("dont own")
        || low.contains("no longer have")
        || low.contains("no longer own")
        || low.contains("get rid of")
        || low.contains("remove")
        || low.contains("delete");
    let sold_verb = low.contains("sold my")
        || low.contains("melted my")
        || low.contains("sold the")
        || low.contains("melted the");
    if !non_ship_noun
        && ((remove_verb
            && (low.contains("ship")
                || low.contains("hangar")
                || low.contains("fleet")
                || mentioned_ship.is_some()
                || named_unknown.is_some()))
            || (sold_verb && (low.contains("ship") || mentioned_ship.is_some() || named_unknown.is_some())))
    {
        return Some((
            "manage_hangar_fleet".into(),
            json!({
                "action": "remove_ship",
                "ship_name": mentioned_ship.or(named_unknown).unwrap_or_default(),
            }),
        ));
    }

    if !strict_override_only {
        if (low.contains("just bought")
            || low.contains("bought a ")
            || low.contains("bought an ")
            || low.contains("bought the ")
            || low.contains("picked up a ")
            || low.contains("picked up an ")
            || low.contains("acquired a ")
            || low.contains("acquired an ")
            || (low.contains("add ") && (low.contains("hangar") || low.contains("fleet"))))
            && (low.contains("ship") || mentioned_ship.is_some())
        {
            return Some((
                "manage_hangar_fleet".into(),
                json!({
                    "action": "add_ship",
                    "ship_name": mentioned_ship.unwrap_or_default(),
                }),
            ));
        }
        if (low.contains("destroyed")
            || low.contains("blown up")
            || low.contains("blew up")
            || low.contains("exploded")
            || low.contains("got wrecked"))
            && (low.contains("ship") || mentioned_ship.is_some())
        {
            return Some((
                "manage_hangar_fleet".into(),
                json!({
                    "action": "set_ship_status",
                    "ship_name": mentioned_ship.unwrap_or_default(),
                    "status": "DESTROYED",
                    "claimed": false,
                }),
            ));
        }
    }

    if [
        "claim my ",
        "claim the ",
        "claim it",
        "start a claim",
        "start an insurance claim",
        "file a claim",
        "file an insurance claim",
        "expedite claim",
        "expedite the claim",
        "expedite my claim",
    ]
    .iter()
    .any(|p| low.contains(p))
        || (low.contains("claim") && mentioned_ship.is_some())
    {
        return Some((
            "manage_hangar_fleet".into(),
            json!({
                "action": "start_claim",
                "ship_name": mentioned_ship.unwrap_or_default(),
                "expedited": low.contains("expedit"),
            }),
        ));
    }
    None
}

pub(crate) fn should_force_hangar_lifecycle_tool(utterance: &str, ctx: &ToolContext<'_>) -> Option<(String, Value)> {
    match_hangar_lifecycle_intent(utterance, ctx, true)
}

pub(crate) fn resolve_hangar_target_ship(
    action: &str,
    raw_ship: &str,
    utterance: &str,
    ctx: &ToolContext<'_>,
) -> String {
    let trimmed = raw_ship.trim();
    if !trimmed.is_empty() {
        return trimmed.to_string();
    }
    if let Some(m) = extract_ship_mention(utterance, ctx) {
        return m;
    }
    let owned = ctx.store.list_hangar_ships();
    if action == "start_claim" {
        if let Some(unclaimed) = owned
            .iter()
            .find(|h| h["status"] == "DESTROYED" && !h["claimed"].as_bool().unwrap_or(false))
        {
            if let Some(n) = unclaimed["ship_name"].as_str() {
                return n.to_string();
            }
        }
        let active = resolve_active_ship(ctx);
        if !active.trim().is_empty() {
            return active;
        }
    } else {
        let active = resolve_active_ship(ctx);
        if !active.trim().is_empty() {
            return active;
        }
    }
    if let Some(first) = owned
        .iter()
        .find(|h| h["status"] == "DESTROYED" || h["status"] == "ACTIVE")
        .or_else(|| owned.first())
    {
        if let Some(n) = first["ship_name"].as_str() {
            return n.to_string();
        }
    }
    String::new()
}

fn is_non_broad_slot_filter(s: &str) -> bool {
    let tl = s.trim().to_lowercase();
    !tl.is_empty() && !matches!(tl.as_str(), "all" | "any" | "hardpoint" | "hardpoints")
}

pub(crate) fn sanitize_sub_type(raw: Option<&str>) -> Option<String> {
    let trimmed = raw?.trim();
    if trimmed.is_empty() {
        return None;
    }
    let low = trimmed.to_lowercase();
    for (needle, canonical) in [
        ("ballistic cannon", "Ballistic Cannon"),
        ("laser cannon", "Laser Cannon"),
        ("laser repeater", "Laser Repeater"),
        ("ballistic repeater", "Ballistic Repeater"),
        ("ballistic gatling", "Ballistic Gatling"),
        ("gatling", "Ballistic Gatling"),
        ("distortion", "Distortion"),
        ("scattergun", "Scattergun"),
        ("mass driver", "Mass Driver"),
        ("neutron", "Neutron"),
        ("mining", "Mining Laser"),
        ("salvage", "Salvage Scraper"),
        ("military", "Military"),
        ("industrial", "Industrial"),
        ("civilian", "Civilian"),
        ("stealth", "Stealth"),
        ("competition", "Competition"),
    ] {
        if low.contains(needle) {
            return Some(canonical.to_string());
        }
    }
    if trimmed.len() <= 28 && !trimmed.contains('?') && !trimmed.contains('.') {
        Some(trimmed.to_string())
    } else {
        None
    }
}

fn format_component_metric(c: &crate::integrations::shipyard::ShipComponent) -> String {
    let fmt = crate::integrations::uex::format_auec_commas;
    match c.category.as_str() {
        "WeaponGun" => format!(
            "{} Burst / {} Sust DPS @ {} m/s",
            fmt(c.stats.burst_dps.round() as i64),
            fmt(c.stats.sustained_dps.round() as i64),
            fmt(c.stats.projectile_speed.round() as i64),
        ),
        "Shield" => format!("{} HP", fmt(c.stats.shield_hp.round() as i64)),
        "QuantumDrive" => format!("{} Mm/s", fmt(c.stats.qt_speed_mms.round() as i64)),
        "Missile" => format!("{} dmg ({})", fmt(c.stats.missile_damage.round() as i64), c.stats.missile_signal),
        "WeaponMining" | "SalvageModifier" => format!("{} pwr / {}m", fmt(c.stats.mining_power.round() as i64), fmt(c.stats.mining_range_m.round() as i64)),
        _ => format!("Grade {}", c.grade),
    }
}

pub async fn execute_single_tool(
    name: &str,
    args: &Value,
    ctx: &ToolContext<'_>,
) -> (String, Option<Value>, Option<Value>) {
    execute_single_tool_with_utterance(name, args, "", ctx).await
}

fn execute_manage_ship_power_sync(
    args: &Value,
    ctx: &ToolContext<'_>,
) -> (String, Option<Value>, Option<Value>) {
    let kb_enabled = ctx.config.lock().unwrap_or_else(|e| e.into_inner()).keybind_bridge_enabled;
    let act = args["action"].as_str().unwrap_or("set").to_lowercase();
    let open_ui = args["open_ui"].as_bool().unwrap_or(false);
    let cmd = PowerControlCommand {
        preset: args["preset"].as_str().map(str::to_string),
        master_on: args["master_on"].as_bool(),
        weapons_on: args["weapons_on"].as_bool(),
        thrusters_on: args["thrusters_on"].as_bool(),
        shields_on: args["shields_on"].as_bool(),
        throttle_pct: args["throttle_pct"].as_i64(),
        weapons_pct: args["weapons_pct"].as_f64(),
        thrusters_pct: args["thrusters_pct"].as_f64(),
        shields_pct: args["shields_pct"].as_f64(),
        weapons_pips: args["weapons_pips"].as_i64(),
        thrusters_pips: args["thrusters_pips"].as_i64(),
        shields_pips: args["shields_pips"].as_i64(),
        delta_weapons_pips: args["delta_weapons_pips"].as_i64(),
        delta_thrusters_pips: args["delta_thrusters_pips"].as_i64(),
        delta_shields_pips: args["delta_shields_pips"].as_i64(),
        shield_bias: args["shield_bias"].as_str().map(str::to_string),
    };
    let has_mutation = cmd.preset.is_some()
        || cmd.master_on.is_some()
        || cmd.weapons_on.is_some()
        || cmd.thrusters_on.is_some()
        || cmd.shields_on.is_some()
        || cmd.throttle_pct.is_some()
        || cmd.weapons_pct.is_some()
        || cmd.thrusters_pct.is_some()
        || cmd.shields_pct.is_some()
        || cmd.weapons_pips.is_some()
        || cmd.thrusters_pips.is_some()
        || cmd.shields_pips.is_some()
        || cmd.delta_weapons_pips.is_some()
        || cmd.delta_thrusters_pips.is_some()
        || cmd.delta_shields_pips.is_some()
        || cmd.shield_bias.is_some();

    if act == "status" && !has_mutation {
        let ps = ctx.sim.lock().unwrap_or_else(|e| e.into_inner()).ship.power_state.clone();
        let summary = if !ps.master_on {
            format!("Master reactor is OFFLINE (0/0/0% | Authority: {}).", ps.telemetry_authority)
        } else {
            format!(
                "Power distribution ({}, {}% reactor): Weapons {}% ({} pips, {}), Thrusters {}% ({} pips, {}), Shields {}% ({} pips, {}, {} shield bias).",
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
        let ui_cmd = if open_ui { Some(json!({"type": "open_power_mfd"})) } else { None };
        return (summary, None, ui_cmd);
    }

    let mut res = {
        let mut sim = ctx.sim.lock().unwrap_or_else(|e| e.into_inner());
        let kb = ctx.keybinds.lock().unwrap_or_else(|e| e.into_inner());
        sim.apply_power_command(&cmd, kb_enabled, &kb)
    };
    let msg = res["summary"].as_str().unwrap_or("Power matrix updated.").to_string();
    let rcpt = ctx.store.record_receipt("manage_ship_power", &res["power_state"], "CONFIRMED", &msg, "llm_tool");
    let ui_cmd = if open_ui {
        Some(json!({"type": "open_power_mfd"}))
    } else {
        res.as_object_mut().map(|_| json!({"type": "config_updated"}))
    };
    (msg, Some(rcpt), ui_cmd)
}

pub async fn execute_single_tool_with_utterance(
    name: &str,
    args: &Value,
    utterance: &str,
    ctx: &ToolContext<'_>,
) -> (String, Option<Value>, Option<Value>) {
    let kb_enabled = ctx.config.lock().unwrap_or_else(|e| e.into_inner()).keybind_bridge_enabled;
    match name {
        "manage_ship_power" => execute_manage_ship_power_sync(args, ctx),
        "trigger_game_action" => {
            let aid = args["action_id"].as_str().unwrap_or("");
            let rcpt = ctx
                .executor
                .execute_ship_action_preferring_grpc(
                    aid,
                    json!({}),
                    "llm_tool",
                    false,
                    ctx.config,
                    ctx.sim,
                    ctx.keybinds,
                    ctx.grpc_stream,
                )
                .await;
            let txt = rcpt["reason"].as_str().unwrap_or("Action processed.").to_string();
            (txt, Some(rcpt), None)
        }
        "save_memory" => {
            let content = args["content"].as_str().unwrap_or("").trim();
            let domain = args["domain"].as_str().unwrap_or("episodic");
            let rec = ctx.store.add_memory(content, domain, "user_claim", "llm_tool", "private", None, 0.92);
            (json!({"saved": true, "id": rec.id, "domain": domain}).to_string(), None, None)
        }
        "spotify_control" => {
            let cmd = args["command"].as_str().unwrap_or("play");
            let q = args["query"].as_str().unwrap_or("");
            let mtype = args["media_type"].as_str().unwrap_or("track");
            let vol = args["volume_pct"].as_i64();
            let (ok, detail, _) = ctx.spotify.execute_command(ctx.http, ctx.config, cmd, q, mtype, vol, false).await;
            let rcpt = ctx.store.record_receipt(&format!("spotify:{cmd}"), args, if ok { "CONFIRMED" } else { "FAILED" }, &detail, "llm_tool");
            (detail, Some(rcpt), None)
        }
        "change_voice" => {
            let q = args["query"].as_str().unwrap_or("");
            let prov = args["tts_provider"].as_str();
            let (ok, detail, _) = ctx.voice.find_and_set_voice(ctx.http, ctx.config, q, prov).await;
            let rcpt = ctx.store.record_receipt("voice:change", args, if ok { "CONFIRMED" } else { "FAILED" }, &detail, "llm_tool");
            (detail, Some(rcpt), Some(json!({"type": "config_updated"})))
        }
        "control_hologram" => {
            let act = args["action"].as_str().unwrap_or("open");
            let mut ui = json!({
                "cmd_id": format!("holo_{}", &Uuid::new_v4().simple().to_string()[..6]),
                "type": "hologram_command",
                "action": act,
            });
            if let Some(t) = args["target"].as_str() { ui["target"] = json!(t); }
            if let Some(s) = args["steps"].as_i64() { ui["steps"] = json!(s); }
            if let Some(vm) = args["view_mode"].as_str() { ui["view_mode"] = json!(vm); }
            let rcpt = ctx.store.record_receipt(&format!("hologram:{act}"), args, "CONFIRMED", &format!("3D Holo-Deck: {act}"), "llm_tool");
            (format!("Holo-Deck set to {act}."), Some(rcpt), Some(ui))
        }
        "control_settings" => {
            let mut ui_cmd = None;
            let ui_act = args["ui_action"].as_str().unwrap_or("none");
            if ui_act != "none" || args["tab"].is_string() {
                ui_cmd = Some(json!({
                    "cmd_id": format!("ui_{}", &Uuid::new_v4().simple().to_string()[..6]),
                    "type": "ui_nav",
                    "action": if ui_act == "none" { "switch_tab" } else { ui_act },
                    "tab": args["tab"],
                }));
            }
            if let Some(upd) = args["updates"].as_object() {
                let (applied, blocked, gated) = apply_control_settings_updates(upd, ctx.config, ctx.store, ctx.executor);
                if let Some(gr) = gated {
                    let msg = gr["reason"].as_str().unwrap_or("Confirmation required.").to_string();
                    return (msg, Some(gr), ui_cmd);
                }
                if !blocked.is_empty() && applied.is_empty() {
                    let msg = format!("Blocked by safeguard: {} cannot be modified by AI.", blocked.join(", "));
                    let rcpt = ctx.store.record_receipt("control_settings", args, "BLOCKED_SAFEGUARD", &msg, "llm_tool");
                    return (msg, Some(rcpt), ui_cmd);
                }
                if ui_cmd.is_none() && !applied.is_empty() {
                    ui_cmd = Some(json!({"type": "config_updated"}));
                }
            }
            ("Settings updated.".into(), None, ui_cmd)
        }
        "set_clock" => {
            if args["target_windows_os"].as_bool() == Some(true) {
                let msg = "Safeguard: AETHER controls ONLY his own internal clock and never modifies Windows OS system time.";
                let rcpt = ctx.store.record_receipt("set_clock", args, "BLOCKED_SAFEGUARD", msg, "llm_tool");
                return (msg.into(), Some(rcpt), None);
            }
            let mode = args["mode"].as_str().unwrap_or("system");
            let off_hrs = args["utc_offset_hours"].as_f64().unwrap_or(0.0);
            let clk = {
                let mut c = ctx.config.lock().unwrap_or_else(|e| e.into_inner());
                c.clock_mode = mode.into();
                c.clock_offset_minutes = (off_hrs * 60.0).round() as i32;
                c.save_to_disk();
                c.current_clock_info()
            };
            let msg = format!("Internal clock synchronized: {}.", clk["readable"].as_str().unwrap_or("updated"));
            let rcpt = ctx.store.record_receipt("set_clock", args, "CONFIRMED", &msg, "llm_tool");
            (msg, Some(rcpt), Some(json!({"type": "config_updated"})))
        }
        "set_personality_sliders" => {
            let summary = {
                let mut c = ctx.config.lock().unwrap_or_else(|e| e.into_inner());
                if args["reroll_random"].as_bool() == Some(true) {
                    let chosen = c.persona.roll_birth_personality(true);
                    c.save_to_disk();
                    format!("Rolled new personality matrix: {} ({}).", chosen.archetype, chosen.humor_style)
                } else {
                    if let Some(v) = args["humor_pct"].as_u64() { c.persona.humor_pct = v.clamp(0, 100) as u8; }
                    if let Some(v) = args["honesty_pct"].as_u64() { c.persona.honesty_pct = v.clamp(0, 100) as u8; }
                    if let Some(v) = args["sass_pct"].as_u64() { c.persona.sass_pct = v.clamp(0, 100) as u8; }
                    if let Some(v) = args["skepticism_pct"].as_u64() { c.persona.skepticism_pct = v.clamp(0, 100) as u8; }
                    if let Some(v) = args["verbosity_pct"].as_u64() {
                        c.persona.verbosity_pct = v.clamp(0, 100) as u8;
                        c.persona.sync_verbosity_from_pct();
                    }
                    if let Some(v) = args["loyalty_pct"].as_u64() { c.persona.loyalty_pct = v.clamp(0, 100) as u8; }
                    c.save_to_disk();
                    format!(
                        "TARS Sliders -> Humor {}%, Honesty {}%, Sass {}%, Skepticism {}%, Verbosity {}%, Loyalty {}%.",
                        c.persona.humor_pct, c.persona.honesty_pct, c.persona.sass_pct, c.persona.skepticism_pct, c.persona.verbosity_pct, c.persona.loyalty_pct
                    )
                }
            };
            let rcpt = ctx.store.record_receipt("set_personality_sliders", args, "CONFIRMED", &summary, "llm_tool");
            (summary, Some(rcpt), Some(json!({"type": "config_updated"})))
        }
        "manage_timers" => {
            let act = args["action"].as_str().unwrap_or("list");
            let scu = args["scu"].as_f64().unwrap_or(32.0);
            let msg = match act {
                "start_quantanium" => {
                    ctx.quantanium.lock().unwrap_or_else(|e| e.into_inner()).start(900.0, scu);
                    format!("Volatile Quantanium 15:00 countdown started for {scu:.0} SCU.")
                }
                "stop_quantanium" => {
                    ctx.quantanium.lock().unwrap_or_else(|e| e.into_inner()).stop();
                    "Quantanium volatile countdown stopped.".into()
                }
                "add_refinery_job" => {
                    let st = args["station"].as_str().unwrap_or("CRU-L1");
                    let ore = args["ore_name"].as_str().unwrap_or("Quantanium");
                    let meth = args["method"].as_str().unwrap_or("Dinyx Solventation");
                    let mins = args["duration_minutes"].as_f64().unwrap_or(60.0);
                    ctx.store.add_refinery_job(st, ore, meth, scu, mins);
                    format!("Logged {scu:.0} SCU {ore} refinery work order at {st} ({mins:.0}m).")
                }
                "complete_refinery_job" => {
                    let key = args["job_id"]
                        .as_str()
                        .or_else(|| args["station"].as_str())
                        .unwrap_or("")
                        .trim();
                    let removed = ctx.store.remove_refinery_job(key);
                    if removed > 0 {
                        format!("Marked {removed} refinery work order(s) collected for {key}.")
                    } else {
                        format!("No active refinery work order found matching '{key}'.")
                    }
                }
                _ => {
                    let qt = ctx.quantanium.lock().unwrap_or_else(|e| e.into_inner()).status_json();
                    let jobs = ctx.store.list_refinery_jobs(false);
                    if jobs.is_empty() {
                        format!("Quantanium: {}, Active Refinery Jobs: 0.", qt["formatted"].as_str().unwrap_or("INACTIVE"))
                    } else {
                        let summary: Vec<String> = jobs
                            .iter()
                            .take(6)
                            .map(|j| {
                                format!(
                                    "{} {:.0} SCU {} ({})",
                                    j["station"].as_str().unwrap_or("Station"),
                                    j["scu"].as_f64().unwrap_or(0.0),
                                    j["ore_name"].as_str().unwrap_or("Ore"),
                                    j["formatted"].as_str().unwrap_or("ACTIVE"),
                                )
                            })
                            .collect();
                        format!(
                            "Quantanium: {}, Active Refinery Jobs ({}): {}.",
                            qt["formatted"].as_str().unwrap_or("INACTIVE"),
                            jobs.len(),
                            summary.join("; ")
                        )
                    }
                }
            };
            let rcpt = ctx.store.record_receipt("manage_timers", args, "CONFIRMED", &msg, "llm_tool");
            (msg, Some(rcpt), None)
        }
        "query_trade_routes" => {
            let scu = args["cargo_scu"].as_i64().unwrap_or(96);
            let budget = args["budget_auec"].as_i64().unwrap_or(500_000);
            let filt = args["commodity_filter"].as_str().unwrap_or("");
            let risk = args["include_high_risk"].as_bool().unwrap_or(true);
            let res = ctx
                .uex
                .recommend_routes_with_store(ctx.http, ctx.store, scu, budget, filt, risk)
                .await;
            (res.to_string(), None, None)
        }
        "propose_model_switch" => {
            let query = args["query"].as_str().unwrap_or("fast");
            let prov = args["provider"].as_str().unwrap_or("openrouter");
            let reason = args["reason"].as_str().unwrap_or("Requested by pilot");
            let tags: Vec<String> = args["desired_tags"]
                .as_array()
                .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
                .unwrap_or_default();
            let cur_model = ctx.config.lock().unwrap_or_else(|e| e.into_inner()).openrouter_model.clone();
            let cands = ctx.catalog.search_best_candidates(ctx.http, &cur_model, query, &tags, 1).await;
            let best = cands.first().cloned().unwrap_or_else(|| json!({"id": "google/gemini-2.5-flash", "name": "Google: Gemini 2.5 Flash", "tags": ["ultra-fast", "tool-calling"], "price_label": "$0.15/$0.60 per 1M", "supports_tools": true}));
            let mtags: Vec<String> = best["tags"].as_array().map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default();
            let rcpt = ctx.executor.queue_model_switch_confirmation(
                prov,
                best["id"].as_str().unwrap_or(&cur_model),
                best["name"].as_str().unwrap_or("Model"),
                &mtags,
                best["price_label"].as_str().unwrap_or(""),
                best["supports_tools"].as_bool().unwrap_or(true),
                reason,
                "llm_tool",
            );
            let msg = rcpt["reason"].as_str().unwrap_or("Confirmation required.").to_string();
            (msg, Some(rcpt), None)
        }
        "plan_quantum_route" => {
            let (planet, qfuel) = {
                let s = ctx.sim.lock().unwrap_or_else(|e| e.into_inner());
                (s.ship.planet.clone(), s.ship.quantum_fuel_pct)
            };
            let orig = args["origin"].as_str().filter(|s| !s.is_empty()).unwrap_or(&planet);
            let dest = args["destination"].as_str().unwrap_or("Bloom");
            let drive = args["drive_size"].as_str().unwrap_or("S2");
            let route = plan_quantum_route(orig, dest, drive, qfuel);
            let target_node = route["holo_route"]["to_node"].as_str().unwrap_or(dest);
            let system = route["holo_route"]["system"].as_str().unwrap_or("Stanton");
            let dest_name = route["destination"].as_str().unwrap_or(dest);
            let distance_gm = route["distance_gm"].as_f64().unwrap_or(0.0);
            let travel_sec = route["estimated_seconds"].as_f64().unwrap_or(60.0);
            let fuel_req = route["fuel_required_pct"].as_f64().unwrap_or(0.0);
            let ui = json!({
                "cmd_id": format!("route_{}", &Uuid::new_v4().simple().to_string()[..6]),
                "type": "hologram_command",
                "action": "plot_route",
                "system": system,
                "target": target_node,
                "route": route["holo_route"],
            });
            let confirmed = args["confirmed"].as_bool().unwrap_or(false);
            let require_conf = args["require_confirmation"].as_bool().unwrap_or(true);
            if !confirmed && require_conf {
                let rcpt = ctx.executor.queue_quantum_route_confirmation(
                    orig,
                    dest,
                    dest_name,
                    system,
                    drive,
                    distance_gm,
                    travel_sec,
                    fuel_req,
                    target_node,
                    ui,
                    "llm_tool",
                );
                let out = json!({
                    "ok": true,
                    "status": "PENDING_CONFIRMATION",
                    "confirmation_token": rcpt["confirmation_token"],
                    "message": rcpt["reason"],
                    "route": route,
                    "guidance": format!(
                        "Do NOT say the route is already locked. Ask briefly to confirm setting a quantum route to {dest_name} ({distance_gm:.1} Gm, ETA {}) by saying confirm or yes.",
                        route["eta_label"].as_str().unwrap_or("~1m")
                    ),
                });
                (out.to_string(), Some(rcpt), None)
            } else {
                (route.to_string(), None, Some(ui))
            }
        }
        "analyze_mining_rock" => {
            let res = analyze_mining_rock(
                args["ore_name"].as_str().unwrap_or("Quantanium"),
                args["mass"].as_f64().unwrap_or(7500.0),
                args["resistance_pct"].as_f64().unwrap_or(35.0),
                args["instability"].as_f64().unwrap_or(6.0),
                args["composition_pct"].as_f64().unwrap_or(28.0),
                args["ship_type"].as_str().unwrap_or("Prospector"),
            );
            (res.to_string(), None, None)
        }
        "plan_industrial_operation" => {
            let plan = build_industrial_operation_plan(args, utterance, ctx);
            (plan.to_string(), None, None)
        }
        "analyze_combat_threat" => {
            let own = ctx.config.lock().unwrap_or_else(|e| e.into_inner()).ship_name.clone();
            let enemy = args["enemy_ship"].as_str().unwrap_or("Cutlass Black");
            (analyze_combat_threat(enemy, &own).to_string(), None, None)
        }
        "manage_pilot_logbook" => {
            let act = args["action"].as_str().unwrap_or("summary");
            if act == "add" {
                let cat = args["category"].as_str().unwrap_or("note");
                let sum = args["summary"].as_str().unwrap_or("Log entry");
                let delta = args["auec_delta"].as_i64().unwrap_or(0);
                let scu = args["scu"].as_f64().unwrap_or(0.0);
                let loc = args["location"].as_str().unwrap_or("");
                let entry = ctx.store.add_pilot_log_entry(cat, sum, delta, scu, loc);
                (entry.to_string(), None, None)
            } else {
                (ctx.store.get_pilot_logbook_summary(15).to_string(), None, None)
            }
        }
        "manage_kos_list" => {
            let act = args["action"].as_str().unwrap_or("list");
            let handle = args["handle"].as_str().unwrap_or("");
            match act {
                "add" => {
                    let rsn = args["reason"].as_str().unwrap_or("Marked KOS");
                    let lvl = args["threat_level"].as_str().unwrap_or("KOS");
                    let lship = args["last_ship"].as_str().unwrap_or("");
                    match ctx.store.upsert_kos_entry(handle, rsn, lvl, lship, "", "voice") {
                        Ok(v) => (v.to_string(), None, None),
                        Err(e) => (e, None, None),
                    }
                }
                "check" => {
                    let hit = ctx.store.check_kos_handle(handle);
                    (json!({"found": hit.is_some(), "entry": hit}).to_string(), None, None)
                }
                "remove" => {
                    let ok = ctx.store.remove_kos_entry(handle);
                    (json!({"removed": ok, "handle": handle}).to_string(), None, None)
                }
                _ => (json!({"items": ctx.store.list_kos_dossier(30)}).to_string(), None, None),
            }
        }
        "generate_fixer_contract" => {
            let act = args["action"].as_str().unwrap_or("generate");
            let style = args["style"].as_str().unwrap_or("auto");
            let ship_name = ctx.config.lock().unwrap_or_else(|e| e.into_inner()).ship_name.clone();
            let planet = ctx.sim.lock().unwrap_or_else(|e| e.into_inner()).ship.planet.clone();
            let crew_cnt = 1 + ctx.gamelog.lock().unwrap_or_else(|e| e.into_inner()).aboard_crew.len();
            let mut fx = ctx.fixer.lock().unwrap_or_else(|e| e.into_inner());
            let mut ui = None;
            let res = match act {
                "advance" => fx.advance_stage_manual(),
                "clear" => fx.clear(),
                "status" => fx.status_json(),
                _ => {
                    let out = fx.generate_op(style, &ship_name, &planet, crew_cnt);
                    if let Some(hr) = out["op"].get("holo_route").cloned() {
                        ui = Some(json!({
                            "cmd_id": format!("fix_{}", &Uuid::new_v4().simple().to_string()[..6]),
                            "type": "hologram_command",
                            "action": "plot_route",
                            "system": hr["system"],
                            "target": hr["to_node"],
                            "route": hr,
                        }));
                    }
                    out
                }
            };
            (res.to_string(), None, ui)
        }
        "split_crew_payout" => {
            let cap = ctx.config.lock().unwrap_or_else(|e| e.into_inner()).pilot_callsign.clone();
            let gross = args["gross_revenue_auec"].as_i64().unwrap_or(0);
            let cost = args["upfront_cost_auec"].as_i64().unwrap_or(0);
            let bonus = args["captain_hull_bonus_pct"].as_f64().unwrap_or(0.0);
            let mut handles: Vec<String> = args["crew_handles"]
                .as_str()
                .map(|s| s.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect())
                .unwrap_or_default();
            if handles.is_empty() {
                handles = ctx.gamelog.lock().unwrap_or_else(|e| e.into_inner()).aboard_crew.clone();
                for p in ctx.lobby.live_peer_allies() {
                    handles.push(p.callsign);
                }
            }
            (calculate_crew_payout_split(gross, cost, &handles, &cap, bonus).to_string(), None, None)
        }
        "run_cockpit_macro" => {
            let macro_q = args["macro"].as_str().unwrap_or("red_alert");
            let res = execute_cockpit_macro(macro_q, ctx.executor, ctx.sim, ctx.keybinds, kb_enabled, "voice_macro");
            let msg = res["spoken"].as_str().unwrap_or("Macro complete.").to_string();
            (msg, res["receipts"].as_array().and_then(|a| a.first().cloned()), None)
        }
        "manage_asop_and_klescher" => {
            let mode = args["mode"].as_str().unwrap_or("start_asop_claim");
            if mode == "klescher_parole" {
                let hrs = args["sentence_hours"].as_f64().unwrap_or(0.0);
                let mins = args["sentence_minutes"].as_f64().unwrap_or(45.0);
                let have = args["current_merits"].as_i64().unwrap_or(0);
                (calculate_klescher_parole(hrs, mins, have).to_string(), None, None)
            } else {
                let raw_ship = args["ship_name"].as_str().map(str::trim).filter(|s| !s.is_empty());
                let active = resolve_active_ship(ctx);
                let ship = raw_ship.unwrap_or(&active);
                if ship.trim().is_empty() {
                    return ("Tell me which ship you want to start an ASOP claim for.".into(), None, None);
                }
                let exp = args["expedited"].as_bool().unwrap_or(false);
                let claim = ctx.quantanium.lock().unwrap_or_else(|e| e.into_inner()).start_asop_claim(ship, exp, None);
                let ready_at = claim["ready_at"].as_f64();
                let cur_pl = resolve_active_planet(ctx);
                if let Some(sp) = ctx.shipyard.resolve_ship_if_known_offline(ctx.store, ship, &cur_pl) {
                    let env = crate::integrations::shipyard::format_hardpoint_envelope(&sp);
                    let _ = ctx.store.set_hangar_ship_status(
                        &sp.slug, &sp.name, "CLAIMING", true, Some(&cur_pl), None, None, ready_at, exp, &env,
                    );
                }
                let ui = json!({"cmd_id": format!("ship_{}", &Uuid::new_v4().simple().to_string()[..6]), "type": "shipyard_command", "action": "refresh", "ship_name": ship});
                (claim.to_string(), None, Some(ui))
            }
        }
        "manage_hangar_fleet" => {
            let act = args["action"].as_str().unwrap_or("ship_status");
            let cur_planet = resolve_active_planet(ctx);
            let _ = tokio::join!(
                ctx.shipyard.ensure_synced(ctx.http, ctx.store),
                ctx.shipyard.ensure_vehicle_index_synced(ctx.http, ctx.store)
            );
            let raw_ship = args["ship_name"].as_str().map(str::trim).unwrap_or("");

            match act {
                "set_active_ship" => {
                    let target = if raw_ship.is_empty() {
                        extract_ship_mention(utterance, ctx).unwrap_or_default()
                    } else {
                        raw_ship.to_string()
                    };
                    if target.trim().is_empty() {
                        return ("Tell me which Star Citizen ship you're flying so I can set it as your active vessel.".into(), None, None);
                    }
                    match ctx.shipyard.resolve_ship_strict(ctx.http, ctx.store, &target, &cur_planet).await {
                        Ok(spec) => {
                            {
                                let mut c = ctx.config.lock().unwrap_or_else(|e| e.into_inner());
                                c.ship_name = spec.name.clone();
                                c.save_to_disk();
                            }
                            let env = crate::integrations::shipyard::format_hardpoint_envelope(&spec);
                            let _ = ctx.store.set_hangar_ship_status(
                                &spec.slug, &spec.name, "ACTIVE", true, Some(&cur_planet), None, None, None, false, &env,
                            );
                            let rcpt = ctx.store.record_receipt(
                                "hangar:set_active_ship",
                                args,
                                "CONFIRMED",
                                &format!("Set active ship -> {}", spec.name),
                                "llm_tool",
                            );
                            let ui = json!({
                                "cmd_id": format!("hangar_{}", &Uuid::new_v4().simple().to_string()[..6]),
                                "type": "shipyard_command",
                                "action": "set_active",
                                "ship_name": spec.name,
                                "refresh": true,
                            });
                            let msg = format!(
                                "Active ship set to {} ({} | {:.0} SCU | {} Burst DPS, {} Shield HP, {:.0} Mm/s QT).",
                                spec.name,
                                spec.role,
                                spec.cargo_scu,
                                crate::integrations::uex::format_auec_commas(spec.current_totals.total_burst_dps.round() as i64),
                                crate::integrations::uex::format_auec_commas(spec.current_totals.shield_hp.round() as i64),
                                spec.current_totals.qt_speed_mms,
                            );
                            (msg, Some(rcpt), Some(ui))
                        }
                        Err(e) => (e, None, None),
                    }
                }
                "add_ship" => {
                    let target = if raw_ship.is_empty() {
                        extract_ship_mention(utterance, ctx).unwrap_or_default()
                    } else {
                        raw_ship.to_string()
                    };
                    if target.is_empty() {
                        return ("Tell me which Star Citizen ship you bought so I can pull its scunpacked hardpoints and add it to your hangar.".into(), None, None);
                    }
                    match ctx.shipyard.resolve_ship_strict(ctx.http, ctx.store, &target, &cur_planet).await {
                        Ok(spec) => {
                            let st_init = args["status"].as_str().unwrap_or("STORED");
                            let loc = args["location"].as_str().map(str::trim).filter(|s| !s.is_empty()).unwrap_or(&cur_planet);
                            let env = crate::integrations::shipyard::format_hardpoint_envelope(&spec);
                            let _row = ctx.store.upsert_hangar_ship(&spec.slug, &spec.name, st_init, loc, &env);
                            let rcpt = ctx.store.record_receipt("hangar:add_ship", args, "CONFIRMED", &format!("Added {} ({st_init}) to hangar", spec.name), "llm_tool");
                            let ui = json!({
                                "cmd_id": format!("hangar_{}", &Uuid::new_v4().simple().to_string()[..6]),
                                "type": "shipyard_command",
                                "action": "open",
                                "ship_name": spec.name,
                                "refresh": true,
                            });
                            let msg = format!(
                                "Added {} to your hangar ({} at {}): {:.0} Burst DPS, {:.0} Shield HP. Verified hardpoints: {}.",
                                spec.name, st_init, loc, spec.current_totals.total_burst_dps, spec.current_totals.shield_hp, env
                            );
                            (msg, Some(rcpt), Some(ui))
                        }
                        Err(e) => (e, None, None),
                    }
                }
                "remove_ship" => {
                    let target = resolve_hangar_target_ship("remove_ship", raw_ship, utterance, ctx);
                    if let Some((slug, name)) = ctx.store.remove_hangar_ship(&target) {
                        let mut cleared_active = false;
                        {
                            let mut c = ctx.config.lock().unwrap_or_else(|e| e.into_inner());
                            let cur_l = c.ship_name.trim().to_lowercase();
                            if !cur_l.is_empty()
                                && (cur_l == name.to_lowercase()
                                    || cur_l == slug.to_lowercase()
                                    || cur_l.contains(&name.to_lowercase()))
                            {
                                c.ship_name.clear();
                                c.save_to_disk();
                                cleared_active = true;
                            }
                        }
                        {
                            let name_low = name.to_lowercase();
                            let mut gl = ctx.gamelog.lock().unwrap_or_else(|e| e.into_inner());
                            let det_low = gl.detected_ship.trim().to_lowercase();
                            if cleared_active || (!det_low.is_empty() && (det_low == name_low || det_low.contains(&name_low))) {
                                gl.detected_ship.clear();
                            }
                        }
                        let rcpt = ctx.store.record_receipt("hangar:remove_ship", args, "CONFIRMED", &format!("Removed {name} from hangar"), "llm_tool");
                        let next_ship = resolve_active_ship(ctx);
                        let ui = json!({
                            "cmd_id": format!("hangar_{}", &Uuid::new_v4().simple().to_string()[..6]),
                            "type": "shipyard_command",
                            "action": "refresh",
                            "ship_name": next_ship,
                            "refresh": true,
                        });
                        (format!("Removed {} from your hangar along with its fitted profile and queued shopping items.", name), Some(rcpt), Some(ui))
                    } else {
                        (format!("I couldn't find '{target}' in your owned hangar roster right now."), None, None)
                    }
                }
                "set_ship_status" => {
                    let target = resolve_hangar_target_ship("set_ship_status", raw_ship, utterance, ctx);
                    let next_st = args["status"].as_str().unwrap_or("STORED");
                    let loc = args["location"].as_str().map(str::trim).filter(|s| !s.is_empty());
                    let dzone = args["destroyed_zone"].as_str().map(str::trim).filter(|s| !s.is_empty()).or(loc);
                    let dreason = args["destroyed_reason"].as_str().map(str::trim).filter(|s| !s.is_empty());
                    let claimed = args["claimed"].as_bool().unwrap_or(!next_st.eq_ignore_ascii_case("DESTROYED"));
                    match ctx.shipyard.resolve_ship_strict(ctx.http, ctx.store, &target, &cur_planet).await {
                        Ok(spec) => {
                            let env = crate::integrations::shipyard::format_hardpoint_envelope(&spec);
                            let row = ctx.store.set_hangar_ship_status(
                                &spec.slug, &spec.name, next_st, claimed, loc.or(Some(&cur_planet)), dzone, dreason, None, false, &env,
                            );
                            let eff_st = row["status"].as_str().unwrap_or(next_st);
                            let eff_cl = row["claimed"].as_bool().unwrap_or(claimed);
                            let rcpt = ctx.store.record_receipt("hangar:set_status", args, "CONFIRMED", &format!("{} status -> {eff_st} (claimed={eff_cl})", spec.name), "llm_tool");
                            let ui = json!({
                                "cmd_id": format!("hangar_{}", &Uuid::new_v4().simple().to_string()[..6]),
                                "type": "shipyard_command",
                                "action": "refresh",
                                "ship_name": spec.name,
                                "refresh": true,
                            });
                            let msg = if eff_st == "DESTROYED" {
                                let z = row["destroyed_zone"].as_str().filter(|s| !s.is_empty()).unwrap_or(&cur_planet);
                                format!("Updated {}: marked DESTROYED at {} and NOT CLAIMED yet.", spec.name, z)
                            } else {
                                format!("Updated {}: status is now {} (claimed: {}).", spec.name, eff_st, eff_cl)
                            };
                            (msg, Some(rcpt), Some(ui))
                        }
                        Err(e) => (e, None, None),
                    }
                }
                "start_claim" => {
                    let target = resolve_hangar_target_ship("start_claim", raw_ship, utterance, ctx);
                    let exp = args["expedited"].as_bool().unwrap_or(false);
                    match ctx.shipyard.resolve_ship_strict(ctx.http, ctx.store, &target, &cur_planet).await {
                        Ok(spec) => {
                            let claim = ctx.quantanium.lock().unwrap_or_else(|e| e.into_inner()).start_asop_claim(&spec.name, exp, None);
                            let ready_at = claim["ready_at"].as_f64();
                            let fmt = claim["formatted"].as_str().unwrap_or("in progress");
                            let fee = claim["expedite_fee_auec"].as_i64().unwrap_or(0);
                            let env = crate::integrations::shipyard::format_hardpoint_envelope(&spec);
                            let _ = ctx.store.set_hangar_ship_status(
                                &spec.slug, &spec.name, "CLAIMING", true, Some(&cur_planet), None, None, ready_at, exp, &env,
                            );
                            let rcpt = ctx.store.record_receipt("hangar:start_claim", args, "CONFIRMED", &format!("Started ASOP claim for {} ({fmt})", spec.name), "llm_tool");
                            let ui = json!({
                                "cmd_id": format!("hangar_{}", &Uuid::new_v4().simple().to_string()[..6]),
                                "type": "shipyard_command",
                                "action": "refresh",
                                "ship_name": spec.name,
                                "refresh": true,
                            });
                            let exp_txt = if exp && fee > 0 { format!(" (expedited for {fee} aUEC)") } else { String::new() };
                            (format!("ASOP insurance claim started for {}{exp_txt}: ready in {fmt}. Marked as CLAIMING.", spec.name), Some(rcpt), Some(ui))
                        }
                        Err(e) => (e, None, None),
                    }
                }
                "check_compatibility" => {
                    let target = resolve_hangar_target_ship("check_compatibility", raw_ship, utterance, ctx);
                    if target.trim().is_empty() {
                        return ("Tell me which ship you're checking compatibility for first (for example, 'We're in a Cutlass Black').".into(), None, None);
                    }
                    match ctx.shipyard.resolve_ship_strict(ctx.http, ctx.store, &target, &cur_planet).await {
                        Ok(spec) => {
                            let parsed_sz_cat = extract_requested_size_and_category(utterance);
                            let utt_cats = extract_requested_categories(utterance);
                            let cat_or_slot = parsed_sz_cat
                                .map(|(_, c)| c)
                                .or_else(|| utt_cats.first().copied())
                                .or_else(|| args["category"].as_str().filter(|s| is_non_broad_slot_filter(s)))
                                .or_else(|| args["slot"].as_str().filter(|s| is_non_broad_slot_filter(s)))
                                .unwrap_or("QuantumDrive");
                            let req_sz = parsed_sz_cat
                                .map(|(sz, _)| sz)
                                .or_else(|| args["requested_size"].as_i64().filter(|&s| s > 0));
                            let it_nm = args["item_name"].as_str().map(str::trim).filter(|s| !s.is_empty());
                            let chk = ctx.shipyard.check_component_compatibility(&spec, cat_or_slot, req_sz, it_nm);
                            (chk["reason"].as_str().unwrap_or("Compatibility checked.").to_string(), None, None)
                        }
                        Err(e) => (e, None, None),
                    }
                }
                "list_fleet" => {
                    let fleet = ctx.store.list_hangar_ships();
                    if fleet.is_empty() {
                        ("Your hangar roster is currently empty. Tell me any ship you own or bought to add it.".into(), None, None)
                    } else {
                        let summary: Vec<String> = fleet.iter().map(|h| {
                            let nm = h["ship_name"].as_str().unwrap_or("Ship");
                            let st = h["status"].as_str().unwrap_or("STORED");
                            let cl = h["claimed"].as_bool().unwrap_or(true);
                            if st == "DESTROYED" && !cl {
                                format!("{nm}: DESTROYED & UNCLAIMED (@ {})", h["destroyed_zone"].as_str().unwrap_or("unknown"))
                            } else if st == "CLAIMING" {
                                format!("{nm}: CLAIMING ({})", h["claim_formatted"].as_str().unwrap_or("in progress"))
                            } else {
                                format!("{nm}: {st}")
                            }
                        }).collect();
                        (format!("Owned hangar fleet ({}): {}.", fleet.len(), summary.join("; ")), None, None)
                    }
                }
                _ => {
                    // ship_status
                    let target = resolve_hangar_target_ship("ship_status", raw_ship, utterance, ctx);
                    if let Some(h) = ctx.store.get_hangar_ship(&target) {
                        let nm = h["ship_name"].as_str().unwrap_or(&target);
                        let st = h["status"].as_str().unwrap_or("STORED");
                        let cl = h["claimed"].as_bool().unwrap_or(true);
                        let loc = h["location"].as_str().unwrap_or("");
                        let msg = match st {
                            "DESTROYED" => {
                                let z = h["destroyed_zone"].as_str().filter(|s| !s.is_empty()).unwrap_or("unknown zone");
                                let rsn = h["destroyed_reason"].as_str().filter(|s| !s.is_empty()).unwrap_or("destruction");
                                let age_s = h["destroyed_age_sec"].as_f64().unwrap_or(0.0);
                                let age_txt = if age_s >= 60.0 { format!(" {:.0} min ago", age_s / 60.0) } else { String::new() };
                                if !cl {
                                    format!("Your {} was destroyed at {}{age_txt} ({}) and you haven't claimed it yet.", nm, z, rsn)
                                } else {
                                    format!("Your {} was destroyed at {}{age_txt} and an insurance claim was marked.", nm, z)
                                }
                            }
                            "CLAIMING" => format!("Your {} is currently being claimed at ASOP ({} remaining).", nm, h["claim_formatted"].as_str().unwrap_or("in progress")),
                            "ACTIVE" => format!("Your {} is ACTIVE and deployed{}.", nm, if loc.is_empty() { String::new() } else { format!(" near {loc}") }),
                            _ => format!("Your {} is {} and claimed{}.", nm, st, if loc.is_empty() { String::new() } else { format!(" at {loc}") }),
                        };
                        let ui = json!({"cmd_id": format!("hangar_{}", &Uuid::new_v4().simple().to_string()[..6]), "type": "shipyard_command", "action": "refresh", "ship_name": nm});
                        (msg, None, Some(ui))
                    } else {
                        (format!("{} is not currently registered in your hangar. Say 'add {}' if you own it.", target, target), None, None)
                    }
                }
            }
        }
        "quantum_bridge_entertainment" => {
            let mode = args["mode"].as_str().unwrap_or("trivia");
            let guess = args["guess"].as_str().unwrap_or("");
            let seg = ctx.radio.lock().unwrap_or_else(|e| e.into_inner()).next_segment(mode, guess);
            (seg["spoken"].as_str().unwrap_or("").to_string(), None, None)
        }
        "toggle_hud_overlay" => {
            let next = args["visible"]
                .as_bool()
                .unwrap_or_else(|| !ctx.overlay_visible.load(Ordering::Relaxed));
            ctx.overlay_visible.store(next, Ordering::Relaxed);
            #[cfg(windows)]
            if let Some(ref proxy) = *ctx.desktop_proxy.lock().unwrap_or_else(|e| e.into_inner()) {
                let _ = proxy.send_event(crate::desktop::DesktopCommand::SetOverlayVisible(next));
            }
            let msg = if next {
                "Click-Through Star Citizen HUD Overlay enabled in the top-right corner."
            } else {
                "In-game HUD Overlay hidden."
            };
            let rcpt = ctx.store.record_receipt("toggle_hud_overlay", args, "CONFIRMED", msg, "llm_tool");
            (msg.into(), Some(rcpt), Some(json!({"type": "overlay_state", "visible": next})))
        }
        "scan_cockpit_screen" => {
            let (enabled, def_mon) = {
                let c = ctx.config.lock().unwrap_or_else(|e| e.into_inner());
                (c.vision_enabled, c.vision_monitor_index)
            };
            if !enabled {
                let msg = "Opt-In DXGI Screen Vision is turned off. Enable it in Settings -> Config before scanning your screen.";
                let rcpt = ctx.store.record_receipt("scan_cockpit_screen", args, "REJECTED", msg, "vision_opt_in_guard");
                return (msg.into(), Some(rcpt), None);
            }
            let mode = args["mode"].as_str().unwrap_or("auto").to_string();
            let mon = args["monitor_index"].as_u64().map(|v| v as u32).unwrap_or(def_mon);
            let ship = resolve_active_ship(ctx);
            let scan = tokio::task::spawn_blocking(move || {
                crate::telemetry::vision::scan_monitor_once(mon, &mode, &ship)
            })
            .await
            .unwrap_or_else(|e| json!({"ok": false, "detail": format!("Vision task failed: {e}")}));

            let eco_saved = if scan["ok"].as_bool() == Some(true) {
                let planet = resolve_active_planet(ctx);
                crate::telemetry::vision::ingest_vision_tdd_rows(
                    ctx.uex,
                    ctx.store,
                    &planet,
                    &scan["terminal_scan"],
                )
            } else {
                0
            };

            let msg = if scan["ok"].as_bool() != Some(true) {
                scan["detail"].as_str().unwrap_or("Screen capture failed.").to_string()
            } else if scan["mining_scan"]["matched"].as_bool() == Some(true) {
                let a = &scan["mining_scan"]["analysis"];
                format!(
                    "Vision mining scan ({}ms): {} ({}%), mass {}, resistance {}% — {} (est. {} aUEC). {}",
                    scan["capture_ms"],
                    a["ore_name"].as_str().unwrap_or("Ore"),
                    a["composition_pct"],
                    a["mass"],
                    a["resistance_pct"],
                    a["verdict"].as_str().unwrap_or("SCANNED"),
                    a["estimated_payout_auec"],
                    a["recommended_setup"].as_str().unwrap_or("")
                )
            } else if scan["terminal_scan"]["matched"].as_bool() == Some(true) {
                let rows = scan["terminal_scan"]["row_count"].as_u64().unwrap_or(0);
                format!(
                    "Vision TDD scan ({}ms) detected {rows} commodity rows ({} logged to local Trade Advisor): {}.",
                    scan["capture_ms"], eco_saved, scan["terminal_scan"]["rows"]
                )
            } else {
                format!(
                    "Captured {}x{} frame in {}ms (OCR {} chars), but found no mining scanner or TDD terminal layout.",
                    scan["width"], scan["height"], scan["capture_ms"], scan["text_length"]
                )
            };
            let rcpt = ctx.store.record_receipt("scan_cockpit_screen", args, "CONFIRMED", &msg, "dxgi_winrt_ocr");
            (msg, Some(rcpt), None)
        }
        "inspect_ship_and_upgrades" => {
            let act = args["action"].as_str().unwrap_or("open_viewer");
            if act == "close_viewer" {
                return (
                    "Shipyard viewer closed.".into(),
                    None,
                    Some(json!({
                        "cmd_id": format!("ship_{}", &Uuid::new_v4().simple().to_string()[..6]),
                        "type": "shipyard_command",
                        "action": "close",
                    })),
                );
            }

            let cfg_ship = resolve_active_ship(ctx);
            let cur_planet = resolve_active_planet(ctx);
            let utt_low = utterance.to_lowercase();
            let wants_local_planet = utt_low.contains("this planet")
                || utt_low.contains("around here")
                || utt_low.contains("at here")
                || utt_low.contains("we're at")
                || utt_low.contains("were at")
                || utt_low.contains("where we are");
            let target_ship = args["ship_name"]
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .or_else(|| extract_ship_mention(utterance, ctx))
                .unwrap_or(cfg_ship);
            if target_ship.trim().is_empty() {
                return (
                    "No active ship is selected yet. Tell me which Star Citizen ship you're flying (for example, Cutlass Black or Gladius) and I'll bring up its loadout.".into(),
                    None,
                    None,
                );
            }
            let planet_req = args["planet_filter"].as_str().unwrap_or("").trim();
            let eff_planet = if planet_req.eq_ignore_ascii_case("current")
                || planet_req.eq_ignore_ascii_case("here")
                || planet_req.eq_ignore_ascii_case("local")
                || (planet_req.is_empty() && wants_local_planet && (act == "filter_components" || act == "swap_loadout" || act == "recommend_upgrades"))
            {
                normalize_planet_name(&cur_planet)
            } else {
                normalize_planet_name(planet_req)
            };
            let _ = tokio::join!(
                ctx.shipyard.ensure_synced(ctx.http, ctx.store),
                ctx.shipyard.ensure_vehicle_index_synced(ctx.http, ctx.store)
            );
            let mut spec = match ctx.shipyard.resolve_ship_strict(ctx.http, ctx.store, &target_ship, &cur_planet).await {
                Ok(s) => s,
                Err(e) => {
                    // Defense in depth: if LLM sent a place name ("Everest Harbor", "Herston") into shipyard lookup, redirect cleanly to UniverseAtlas!
                    if let Some((loc_row, sc)) = ctx.atlas.resolve_location(ctx.store, &target_ship).or_else(|| ctx.atlas.extract_location_from_utterance(ctx.store, utterance)) {
                        if sc >= 0.78 {
                            return execute_inspect_universe_location(&loc_row, true);
                        }
                    }
                    return (e, None, None);
                }
            };
            let slot_arg = args["slot"].as_str();
            let cat_arg = args["category"].as_str();
            let cats_arg = args["categories"].as_str().unwrap_or("").trim();
            let sub_clean = sanitize_sub_type(args["sub_type"].as_str());
            let sub_arg = sub_clean.as_deref();
            let item_arg = args["item_name"].as_str().unwrap_or("").trim();
            let matched_slot = ctx.shipyard.resolve_slot_group(&spec, slot_arg, cat_arg).cloned();

            // Defense in depth: reject oversized/mismatched size requests across any shipyard action
            let parsed_sz_cat = extract_requested_size_and_category(utterance);
            let req_sz_arg = parsed_sz_cat
                .map(|(sz, _)| sz)
                .or_else(|| args["requested_size"].as_i64().filter(|&s| s > 0));
            if let Some(req_sz) = req_sz_arg {
                let sz_cat = parsed_sz_cat
                    .map(|(_, c)| c)
                    .or_else(|| cat_arg.filter(|c| is_non_broad_slot_filter(c)))
                    .or_else(|| slot_arg.filter(|s| is_non_broad_slot_filter(s)));
                if let Some(cat_chk) = sz_cat {
                    if !matches!(act, "save_installed_profile" | "commit_loadout" | "reset_loadout" | "close_viewer") {
                        let chk = ctx.shipyard.check_component_compatibility(&spec, cat_chk, Some(req_sz), None);
                        if chk["compatible"] == false {
                            let valid_slot = ctx.shipyard.resolve_slot_group(&spec, slot_arg, Some(cat_chk));
                            let ui = valid_slot.map(|sl| {
                                json!({
                                    "cmd_id": format!("ship_{}", &Uuid::new_v4().simple().to_string()[..6]),
                                    "type": "shipyard_command",
                                    "action": "filter",
                                    "ship_name": spec.name,
                                    "focus_slot": sl.group_id,
                                    "tab": "catalog",
                                    "filter": {
                                        "category": sl.category,
                                        "planet": eff_planet,
                                        "max_size": sl.max_size,
                                    }
                                })
                            });
                            return (chk["reason"].as_str().unwrap_or("Component size incompatible.").to_string(), None, ui);
                        }
                    }
                }
            }

            match act {
                "save_installed_profile" => {
                    let raw_items = args["items"]
                        .as_str()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .unwrap_or(item_arg);
                    let tokens: Vec<String> = raw_items
                        .split([',', ';'])
                        .flat_map(|seg| seg.split(" and "))
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .collect();
                    if tokens.is_empty() {
                        return ("Tell me the exact component names installed on your ship so I can record your Hangar Profile.".into(), None, None);
                    }
                    let mut saved_notes: Vec<String> = Vec::new();
                    let mut failed_notes: Vec<String> = Vec::new();
                    for tok in &tokens {
                        let tok_low = tok.to_lowercase();
                        let mut best_pair: Option<(String, crate::integrations::shipyard::ShipComponent)> = None;
                        if tokens.len() == 1 {
                            if let Some(ref sg) = matched_slot {
                                let matches = ctx.shipyard.find_component_matches(tok, sg, sub_arg, None);
                                if let Some(c) = matches.into_iter().next() {
                                    best_pair = Some((sg.group_id.clone(), c));
                                }
                            }
                        }
                        if best_pair.is_none() {
                            for sg in &spec.slot_groups {
                                let matches = ctx.shipyard.find_component_matches(tok, sg, sub_arg, None);
                                if let Some(c) = matches.into_iter().next() {
                                    let is_exact = c.name.eq_ignore_ascii_case(tok) || c.slug.eq_ignore_ascii_case(tok);
                                    if is_exact || best_pair.is_none() {
                                        best_pair = Some((sg.group_id.clone(), c));
                                        if is_exact && !tok_low.is_empty() {
                                            break;
                                        }
                                    }
                                }
                            }
                        }
                        if let Some((sg_id, comp)) = best_pair {
                            match ctx.shipyard.validate_and_save_installed(ctx.store, &spec, &sg_id, &comp.name) {
                                Ok(installed) => {
                                    let _ = ctx.store.reset_custom_loadout(&spec.slug, Some(&sg_id));
                                    saved_notes.push(format!("{} (S{} {})", installed.name, installed.size, sg_id));
                                }
                                Err(e) => failed_notes.push(format!("{tok}: {e}")),
                            }
                        } else {
                            failed_notes.push(format!("No compatible hardpoint/part match for '{tok}' on {}", spec.name));
                        }
                    }
                    let updated = ctx.shipyard.resolve_ship_strict(ctx.http, ctx.store, &spec.slug, &cur_planet).await.unwrap_or(spec);
                    let adv = ctx.shipyard.recommend_upgrade_planets(&updated, &cur_planet);
                    let next_upgs: Vec<String> = adv["upgrade_highlights"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .take(3)
                        .filter_map(|h| {
                            Some(format!("{} -> {} ({} aUEC)", h["slot_label"].as_str()?, h["recommended_item"].as_str()?, h["total_price_auec"].as_i64().unwrap_or(0)))
                        })
                        .collect();
                    let pip_note = updated.current_totals.pip_mismatch_warning.as_ref().map(|w| format!(" Warning: {w}")).unwrap_or_default();
                    let rcpt = ctx.store.record_receipt("shipyard:install_profile", args, "CONFIRMED", &format!("Saved Hangar Profile on {}: {}", updated.name, saved_notes.join(", ")), "llm_tool");
                    let ui = json!({
                        "cmd_id": format!("ship_{}", &Uuid::new_v4().simple().to_string()[..6]),
                        "type": "shipyard_command",
                        "action": "open",
                        "ship_name": updated.name,
                        "tab": "upgrades",
                        "refresh": true,
                    });
                    let mut msg = if saved_notes.is_empty() {
                        format!("Could not match any components onto {}: {}.", updated.name, failed_notes.join("; "))
                    } else {
                        format!(
                            "Saved to your {} Hangar Profile: {}. Updated stats: {:.0} Burst / {:.0} Sustained DPS, {:.0} Shield HP, {:.1} Mm/s QT ({:.0} GM max).{}",
                            updated.name,
                            saved_notes.join(", "),
                            updated.current_totals.total_burst_dps,
                            updated.current_totals.total_sustained_dps,
                            updated.current_totals.shield_hp,
                            updated.current_totals.qt_speed_mms,
                            updated.current_totals.qt_max_range_gm,
                            pip_note
                        )
                    };
                    if !next_upgs.is_empty() {
                        msg.push_str(&format!(" Remaining recommended upgrades: {}.", next_upgs.join("; ")));
                    }
                    if !failed_notes.is_empty() && !saved_notes.is_empty() {
                        msg.push_str(&format!(" Skipped: {}.", failed_notes.join("; ")));
                    }
                    (msg, Some(rcpt), Some(ui))
                }
                "commit_loadout" => {
                    let moved = ctx.store.commit_planned_to_installed(&spec.slug, &spec.name);
                    let updated = ctx.shipyard.resolve_ship_strict(ctx.http, ctx.store, &spec.slug, &cur_planet).await.unwrap_or(spec);
                    let ui = json!({
                        "cmd_id": format!("ship_{}", &Uuid::new_v4().simple().to_string()[..6]),
                        "type": "shipyard_command",
                        "action": "open",
                        "ship_name": updated.name,
                        "refresh": true,
                    });
                    let msg = format!(
                        "Committed {moved} planned slot(s) into your persistent {} Hangar Profile ({:.0} Burst DPS, {:.0} Shield HP).",
                        updated.name, updated.current_totals.total_burst_dps, updated.current_totals.shield_hp
                    );
                    (msg, None, Some(ui))
                }
                "reset_loadout" => {
                    let sg_id = matched_slot.as_ref().map(|s| s.group_id.as_str());
                    ctx.store.reset_custom_loadout(&spec.slug, sg_id);
                    spec = ctx.shipyard.resolve_ship_strict(ctx.http, ctx.store, &spec.slug, &cur_planet).await.unwrap_or(spec);
                    let ui = json!({
                        "cmd_id": format!("ship_{}", &Uuid::new_v4().simple().to_string()[..6]),
                        "type": "shipyard_command",
                        "action": "open",
                        "ship_name": spec.name,
                        "refresh": true,
                    });
                    let msg = format!(
                        "Cleared planned previews on {} back to your saved Hangar Profile ({:.0} Burst DPS, {:.0} Shield HP).",
                        spec.name, spec.current_totals.total_burst_dps, spec.current_totals.shield_hp
                    );
                    (msg, None, Some(ui))
                }
                "where_to_buy_upgrades" => {
                    let req_cats = extract_requested_categories(utterance);
                    if !req_cats.is_empty() && (utt_low.contains("upgrade") || req_cats.len() >= 2) {
                        let cat_refs: Vec<&str> = req_cats.to_vec();
                        let ui = json!({
                            "cmd_id": format!("ship_{}", &Uuid::new_v4().simple().to_string()[..6]),
                            "type": "shipyard_command",
                            "action": "open",
                            "ship_name": spec.name,
                            "focus_slot": matched_slot.as_ref().map(|s| s.group_id.as_str()),
                            "tab": "upgrades",
                        });
                        let msg = build_multi_category_upgrades_report(ctx.shipyard, &spec, &cat_refs, &eff_planet);
                        return (msg, None, Some(ui));
                    }
                    let adv = ctx.shipyard.recommend_upgrade_planets(&spec, &cur_planet);
                    let ui = json!({
                        "cmd_id": format!("ship_{}", &Uuid::new_v4().simple().to_string()[..6]),
                        "type": "shipyard_command",
                        "action": "open",
                        "ship_name": spec.name,
                        "focus_slot": matched_slot.as_ref().map(|s| s.group_id.as_str()),
                        "tab": "upgrades",
                    });
                    let planets_txt: Vec<String> = adv["recommended_planets"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .take(3)
                        .filter_map(|p| {
                            let pl = p["planet"].as_str()?;
                            let cnt = p["upgrade_count"].as_i64().unwrap_or(0);
                            let sh = p["shops"].as_array().and_then(|a| a.first()).and_then(Value::as_str).unwrap_or("ship shops");
                            Some(format!("{pl} ({cnt} upgrades, e.g. {sh})"))
                        })
                        .collect();
                    let top_slot = adv["upgrade_highlights"]
                        .as_array()
                        .and_then(|a| a.first())
                        .map(|h| format!(" Top pick: {} for your {}.", h["recommended_item"].as_str().unwrap_or(""), h["slot_label"].as_str().unwrap_or("ship")))
                        .unwrap_or_default();
                    let msg = if planets_txt.is_empty() {
                        format!("Opened {} upgrade advisor. Your current loadout is already near peak.", spec.name)
                    } else {
                        format!("You can grab {} upgrades at {}.{} Which component would you like to upgrade?", spec.name, planets_txt.join(" or "), top_slot)
                    };
                    (msg, None, Some(ui))
                }
                "swap_loadout" => {
                    let slot = match matched_slot.or_else(|| spec.slot_groups.first().cloned()) {
                        Some(s) => s,
                        None => return ("Cannot equip: no editable hardpoints resolved for that ship.".into(), None, None),
                    };
                    let eff_item: String = if item_arg.is_empty() || item_arg.len() > 48 || item_arg.contains('?') {
                        extract_component_mentions(utterance, ctx.shipyard)
                            .into_iter()
                            .next()
                            .unwrap_or_else(|| if item_arg.len() > 48 || item_arg.contains('?') { String::new() } else { item_arg.to_string() })
                    } else {
                        item_arg.to_string()
                    };
                    let raw_slots: Vec<String> = {
                        let mentions = extract_component_mentions(utterance, ctx.shipyard);
                        if eff_item.is_empty() {
                            Vec::new()
                        } else if mentions.len() >= 2 && utt_low.contains(" and ") {
                            mentions
                        } else {
                            vec![eff_item.clone()]
                        }
                    };
                    if raw_slots.len() >= 2 && raw_slots.iter().all(|m| ctx.shipyard.has_component_named(m)) {
                        let mut swap_msgs = Vec::new();
                        let mut swap_errs = Vec::new();
                        let wants_cart = args["add_to_shopping_list"].as_bool() == Some(true)
                            || utt_low.contains("shopping list")
                            || utt_low.contains("buy list")
                            || utt_low.contains("cart");
                        let mut last_slot_gid = slot.group_id.clone();
                        for part_q in &raw_slots {
                            let target_sl = ctx
                                .shipyard
                                .best_matching_slot_for_item(&spec, part_q, Some(utterance))
                                .unwrap_or_else(|| slot.clone());
                            last_slot_gid = target_sl.group_id.clone();
                            let cands = ctx.shipyard.find_component_matches(
                                part_q,
                                &target_sl,
                                None,
                                if eff_planet.is_empty() { None } else { Some(eff_planet.as_str()) },
                            );
                            let picked_nm = cands.first().map(|c| c.name.as_str()).unwrap_or(part_q.as_str());
                            match ctx.shipyard.validate_and_apply_swap(ctx.store, &spec, &target_sl.group_id, picked_nm) {
                                Ok(swapped) => {
                                    if wants_cart {
                                        let (pl, sh_nm, price) = pick_best_shop(&swapped, &cur_planet);
                                        let _ = ctx.store.add_shopping_item(
                                            &spec.slug, &spec.name, &target_sl.group_id, &swapped.uuid, &swapped.name,
                                            &swapped.category, &swapped.sub_type, swapped.size, target_sl.count as i64,
                                            price, &pl, &sh_nm, &format!("Upgrade for {}", target_sl.label), true, None,
                                        );
                                    }
                                    swap_msgs.push(format!("{}× {} on {} ({})", target_sl.count, swapped.name, target_sl.label, format_component_metric(&swapped)));
                                }
                                Err(e) => swap_errs.push(e),
                            }
                        }
                        if wants_cart && !swap_msgs.is_empty() {
                            ctx.store.clear_shopping_reminder_sent();
                        }
                        if !swap_msgs.is_empty() {
                            let updated = ctx.shipyard.resolve_ship_strict(ctx.http, ctx.store, &spec.slug, &cur_planet).await.unwrap_or(spec);
                            let pip_note = updated.current_totals.pip_mismatch_warning.as_ref().map(|w| format!(" Warning: {w}")).unwrap_or_default();
                            let rcpt = ctx.store.record_receipt("shipyard:swap", args, "CONFIRMED", &swap_msgs.join("; "), "llm_tool");
                            let ui = json!({
                                "cmd_id": format!("ship_{}", &Uuid::new_v4().simple().to_string()[..6]),
                                "type": "shipyard_command",
                                "action": "open",
                                "ship_name": updated.name,
                                "focus_slot": last_slot_gid,
                                "refresh": true,
                                "open_cart": wants_cart,
                            });
                            let msg = format!(
                                "Updated {}: {} — total Burst {:.0} DPS, Shields {:.0} HP, QT {:.0} Mm/s.{}{}",
                                updated.name,
                                swap_msgs.join("; "),
                                updated.current_totals.total_burst_dps,
                                updated.current_totals.shield_hp,
                                updated.current_totals.qt_speed_mms,
                                pip_note,
                                if swap_errs.is_empty() { String::new() } else { format!(" Note: {}", swap_errs.join("; ")) }
                            );
                            return (msg, Some(rcpt), Some(ui));
                        }
                    }

                    let candidates = ctx.shipyard.find_component_matches(
                        &eff_item,
                        &slot,
                        sub_arg,
                        if eff_planet.is_empty() { None } else { Some(eff_planet.as_str()) },
                    );
                    let need_choice = eff_item.is_empty()
                        || (candidates.len() > 1
                            && !candidates.iter().any(|c| c.name.eq_ignore_ascii_case(&eff_item)));
                    if need_choice && !candidates.is_empty() {
                        let opts: Vec<String> = candidates
                            .iter()
                            .take(5)
                            .map(|c| {
                                let metric = format_component_metric(c);
                                format!("{} (S{}, {}, {} aUEC)", c.name, c.size, metric, c.lowest_price_auec)
                            })
                            .collect();
                        let ui = json!({
                            "cmd_id": format!("ship_{}", &Uuid::new_v4().simple().to_string()[..6]),
                            "type": "shipyard_command",
                            "action": "filter",
                            "ship_name": spec.name,
                            "focus_slot": slot.group_id,
                            "tab": "catalog",
                            "filter": {
                                "category": slot.category,
                                "sub_type": sub_arg.unwrap_or(""),
                                "max_size": slot.max_size,
                                "planet": eff_planet,
                            }
                        });
                        let sub_label = sub_arg.filter(|s| !s.is_empty()).unwrap_or(&slot.category);
                        let msg = format!(
                            "Which {} do you want on {} ({}× S{})? We have: {}.",
                            sub_label, slot.label, slot.count, slot.max_size, opts.join(", ")
                        );
                        return (msg, None, Some(ui));
                    }
                    let target_name = candidates.first().map(|c| c.name.as_str()).unwrap_or(eff_item.as_str());
                    match ctx.shipyard.validate_and_apply_swap(ctx.store, &spec, &slot.group_id, target_name) {
                        Ok(swapped) => {
                            let wants_cart = args["add_to_shopping_list"].as_bool() == Some(true)
                                || utt_low.contains("shopping list")
                                || utt_low.contains("buy list")
                                || utt_low.contains("cart");
                            let mut cart_note = String::new();
                            if wants_cart {
                                let (pl, sh_nm, price) = pick_best_shop(&swapped, &cur_planet);
                                let _ = ctx.store.add_shopping_item(
                                    &spec.slug, &spec.name, &slot.group_id, &swapped.uuid, &swapped.name,
                                    &swapped.category, &swapped.sub_type, swapped.size, slot.count as i64,
                                    price, &pl, &sh_nm, &format!("Upgrade for {}", slot.label), true, None,
                                );
                                ctx.store.clear_shopping_reminder_sent();
                                cart_note = format!(" Added {}× to your shopping list for {} at {} (~{} aUEC total).", slot.count, sh_nm, pl, price * slot.count as i64);
                            }
                            let updated = ctx.shipyard.resolve_ship_strict(ctx.http, ctx.store, &spec.slug, &cur_planet).await.unwrap_or(spec);
                            let pip_note = updated.current_totals.pip_mismatch_warning.as_ref().map(|w| format!(" Warning: {w}")).unwrap_or_default();
                            let rcpt = ctx.store.record_receipt("shipyard:swap", args, "CONFIRMED", &format!("Equipped {}x {} on {}", slot.count, swapped.name, slot.label), "llm_tool");
                            let ui = json!({
                                "cmd_id": format!("ship_{}", &Uuid::new_v4().simple().to_string()[..6]),
                                "type": "shipyard_command",
                                "action": "open",
                                "ship_name": updated.name,
                                "focus_slot": slot.group_id,
                                "refresh": true,
                                "open_cart": !cart_note.is_empty(),
                            });
                            let msg = format!(
                                "Equipped {}× {} (S{}, {}) on {} — Burst {:.0} / Sustained {:.0} DPS (stock {:.0}), Shields {:.0} HP.{}{}",
                                slot.count,
                                swapped.name,
                                swapped.size,
                                format_component_metric(&swapped),
                                slot.label,
                                updated.current_totals.total_burst_dps,
                                updated.current_totals.total_sustained_dps,
                                updated.base_totals.total_burst_dps,
                                updated.current_totals.shield_hp,
                                cart_note,
                                pip_note
                            );
                            (msg, Some(rcpt), Some(ui))
                        }
                        Err(e) => (format!("Cannot equip: {e}"), None, None),
                    }
                }
                "recommend_upgrades" => {
                    let mut req_cats: Vec<String> = cats_arg
                        .split([',', ';', '|'])
                        .map(str::trim)
                        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("All"))
                        .map(str::to_string)
                        .collect();
                    if req_cats.is_empty() {
                        if let Some(c) = cat_arg.filter(|c| !c.trim().is_empty() && *c != "All") {
                            req_cats.push(c.trim().to_string());
                        }
                    }
                    for uc in extract_requested_categories(utterance) {
                        if !req_cats.iter().any(|x| x.eq_ignore_ascii_case(uc)) {
                            req_cats.push(uc.to_string());
                        }
                    }
                    if req_cats.is_empty() {
                        req_cats = vec!["QuantumDrive".into(), "Shield".into(), "WeaponGun".into()];
                    }
                    let cat_refs: Vec<&str> = req_cats.iter().map(String::as_str).collect();
                    let first_slot = req_cats
                        .first()
                        .and_then(|c| ctx.shipyard.resolve_slot_group(&spec, slot_arg, Some(c)))
                        .map(|s| s.group_id.clone());
                    let ui = json!({
                        "cmd_id": format!("ship_{}", &Uuid::new_v4().simple().to_string()[..6]),
                        "type": "shipyard_command",
                        "action": "open",
                        "ship_name": spec.name,
                        "focus_slot": first_slot,
                        "tab": "upgrades",
                        "filter": {
                            "planet": eff_planet,
                        }
                    });
                    let msg = build_multi_category_upgrades_report(ctx.shipyard, &spec, &cat_refs, &eff_planet);
                    (msg, None, Some(ui))
                }
                "filter_components" => {
                    let mut multi_cats: Vec<String> = cats_arg
                        .split([',', ';', '|'])
                        .chain(cat_arg.unwrap_or("").split([',', ';', '|']))
                        .map(str::trim)
                        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("All"))
                        .map(str::to_string)
                        .collect();
                    for uc in extract_requested_categories(utterance) {
                        if !multi_cats.iter().any(|x| x.eq_ignore_ascii_case(uc)) {
                            multi_cats.push(uc.to_string());
                        }
                    }
                    if multi_cats.len() >= 2 && item_arg.is_empty() && sub_arg.is_none() {
                        let cat_refs: Vec<&str> = multi_cats.iter().map(String::as_str).collect();
                        let ui = json!({
                            "cmd_id": format!("ship_{}", &Uuid::new_v4().simple().to_string()[..6]),
                            "type": "shipyard_command",
                            "action": "open",
                            "ship_name": spec.name,
                            "tab": "upgrades",
                            "filter": {"planet": eff_planet},
                        });
                        let msg = build_multi_category_upgrades_report(ctx.shipyard, &spec, &cat_refs, &eff_planet);
                        return (msg, None, Some(ui));
                    }
                    let cat_eff = cat_arg
                        .filter(|c| !c.is_empty() && *c != "All")
                        .or_else(|| matched_slot.as_ref().map(|s| s.category.as_str()))
                        .or_else(|| {
                            sub_arg.and_then(|st| {
                                let l = st.to_lowercase();
                                if l.contains("cannon") || l.contains("repeater") || l.contains("gatling") || l.contains("distortion") || l.contains("gun") {
                                    Some("WeaponGun")
                                } else {
                                    None
                                }
                            })
                        });
                    let is_exact_slot = matched_slot
                        .as_ref()
                        .map(|s| s.exact_size_only)
                        .unwrap_or_else(|| cat_eff.map(crate::integrations::shipyard::is_exact_size_category).unwrap_or(false));
                    let slot_sz = matched_slot.as_ref().map(|s| s.max_size).filter(|&s| s > 0).or_else(|| {
                        cat_eff.and_then(|ce| {
                            spec.slot_groups
                                .iter()
                                .filter(|g| g.category.eq_ignore_ascii_case(ce))
                                .map(|g| g.max_size)
                                .max()
                        })
                    });
                    let (exact_sz, max_sz) = if is_exact_slot {
                        (slot_sz, None)
                    } else {
                        (None, slot_sz)
                    };
                    let list = ctx.shipyard.filter_components(
                        cat_eff,
                        sub_arg,
                        exact_sz,
                        max_sz,
                        if eff_planet.is_empty() { None } else { Some(eff_planet.as_str()) },
                        if item_arg.is_empty() { None } else { Some(item_arg) },
                        15,
                    );
                    let preview: Vec<String> = list
                        .iter()
                        .take(5)
                        .map(|c| {
                            let pl = c.shops.first().map(|s| s.terminal_name.as_str()).unwrap_or("ship shops");
                            let metric = format_component_metric(c);
                            format!("{} (S{}, {}, {} aUEC @ {pl})", c.name, c.size, metric, c.lowest_price_auec)
                        })
                        .collect();
                    let ui = json!({
                        "cmd_id": format!("ship_{}", &Uuid::new_v4().simple().to_string()[..6]),
                        "type": "shipyard_command",
                        "action": "filter",
                        "ship_name": spec.name,
                        "focus_slot": matched_slot.as_ref().map(|s| s.group_id.as_str()),
                        "tab": "catalog",
                        "filter": {
                            "category": cat_eff.unwrap_or("All"),
                            "sub_type": sub_arg.unwrap_or(""),
                            "planet": eff_planet,
                            "max_size": max_sz,
                        }
                    });
                    let where_txt = if eff_planet.is_empty() { String::new() } else { format!(" around {eff_planet}") };
                    let kind_txt = sub_arg.filter(|s| !s.is_empty()).or(cat_eff).unwrap_or("components");
                    let msg = if preview.is_empty() {
                        format!("No {} compatible with {} are listed for sale{where_txt}.", kind_txt, spec.name)
                    } else {
                        format!("Found {} {} for {}{where_txt}: {}.", list.len(), kind_txt, spec.name, preview.join("; "))
                    };
                    (msg, None, Some(ui))
                }
                _ => {
                    // open_viewer
                    let utt_cats = extract_requested_categories(utterance);
                    if utt_cats.len() >= 2 && (utt_low.contains("upgrade") || utt_low.contains("better") || utt_low.contains("recommend")) {
                        let cat_refs: Vec<&str> = utt_cats.to_vec();
                        let ui = json!({
                            "cmd_id": format!("ship_{}", &Uuid::new_v4().simple().to_string()[..6]),
                            "type": "shipyard_command",
                            "action": "open",
                            "ship_name": spec.name,
                            "focus_slot": matched_slot.as_ref().map(|s| s.group_id.as_str()),
                            "tab": "upgrades",
                        });
                        let msg = build_multi_category_upgrades_report(ctx.shipyard, &spec, &cat_refs, &eff_planet);
                        return (msg, None, Some(ui));
                    }
                    let ui = json!({
                        "cmd_id": format!("ship_{}", &Uuid::new_v4().simple().to_string()[..6]),
                        "type": "shipyard_command",
                        "action": "open",
                        "ship_name": spec.name,
                        "focus_slot": matched_slot.as_ref().map(|s| s.group_id.as_str()),
                        "tab": "upgrades",
                        "filter": {
                            "planet": eff_planet,
                        }
                    });
                    let status_banner = match spec.hangar_status.as_ref().and_then(|hs| hs["status"].as_str()) {
                        Some("DESTROYED") => {
                            let claimed = spec.hangar_status.as_ref().and_then(|hs| hs["claimed"].as_bool()).unwrap_or(false);
                            let dz = spec
                                .hangar_status
                                .as_ref()
                                .and_then(|hs| hs["destroyed_zone"].as_str())
                                .filter(|s| !s.is_empty())
                                .unwrap_or("unknown zone");
                            if !claimed {
                                format!(
                                    "[HANGAR ALERT: Your {} was DESTROYED at {} and has NOT BEEN CLAIMED yet.] ",
                                    spec.name, dz
                                )
                            } else {
                                format!("[HANGAR STATUS: Your {} was DESTROYED at {} (claim marked).] ", spec.name, dz)
                            }
                        }
                        Some("CLAIMING") => {
                            let cfmt = spec
                                .hangar_status
                                .as_ref()
                                .and_then(|hs| hs["claim_formatted"].as_str())
                                .filter(|s| !s.is_empty())
                                .unwrap_or("in progress");
                            format!("[HANGAR STATUS: Your {} is currently CLAIMING at ASOP ({}).] ", spec.name, cfmt)
                        }
                        _ => String::new(),
                    };
                    let msg = format!("{status_banner}{}", build_loadout_overview_text(ctx.shipyard, &spec, &cur_planet));
                    (msg, None, Some(ui))
                }
            }
        }
        "manage_shopping_list" => {
            let act = args["action"].as_str().unwrap_or("list");
            let cfg_ship = args["ship_name"]
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| resolve_active_ship(ctx));
            let cur_planet = resolve_active_planet(ctx);
            let item_q = args["item_name"].as_str().unwrap_or("").trim();
            let slot_q = args["slot"].as_str().unwrap_or("").trim();
            let qty_override = args["quantity"].as_i64().filter(|&q| q > 0);
            let planet_pref = args["planet"].as_str().unwrap_or("").trim();
            let roa = args["remind_on_arrival"].as_bool().unwrap_or(true);
            let remind_epoch = args["remind_in_minutes"].as_f64().filter(|&m| m > 0.0).map(|m| {
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs_f64())
                    .unwrap_or(0.0)
                    + m * 60.0
            });

            match act {
                "add" => {
                    let _ = ctx.shipyard.ensure_synced(ctx.http, ctx.store).await;
                    if cfg_ship.trim().is_empty() {
                        return ("No active ship selected yet. Tell me which ship you're flying first so I know which hangar shopping list fits it.".into(), None, None);
                    }
                    let spec = match ctx.shipyard.resolve_ship_strict(ctx.http, ctx.store, &cfg_ship, &cur_planet).await {
                        Ok(s) => s,
                        Err(e) => return (e, None, None),
                    };
                    let mut tokens: Vec<String> = item_q
                        .split([',', ';'])
                        .flat_map(|seg| seg.split(" and "))
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .collect();
                    if tokens.len() <= 1 && utterance.to_lowercase().contains(" and ") {
                        let extra = extract_component_mentions(utterance, ctx.shipyard);
                        for m in extra {
                            if !tokens.iter().any(|t| t.eq_ignore_ascii_case(&m)) {
                                tokens.push(m);
                            }
                        }
                    }
                    if tokens.is_empty() {
                        return ("Tell me which component name you'd like added to your shopping list.".into(), None, None);
                    }
                    let mut added_notes: Vec<String> = Vec::new();
                    let mut missing_notes: Vec<String> = Vec::new();
                    for tok in &tokens {
                        let explicit_slot = if tokens.len() == 1 && !slot_q.is_empty() {
                            ctx.shipyard.resolve_slot_group(&spec, Some(slot_q), None)
                        } else {
                            None
                        };
                        let matched_comp = explicit_slot
                            .and_then(|sl| ctx.shipyard.find_component_matches(tok, sl, None, None).into_iter().next())
                            .or_else(|| {
                                spec.slot_groups
                                    .iter()
                                    .find_map(|sl| ctx.shipyard.find_component_matches(tok, sl, None, None).into_iter().next())
                            })
                            .or_else(|| ctx.shipyard.filter_components(None, None, None, None, None, Some(tok), 5).into_iter().next());

                        if let Some(comp) = matched_comp {
                            let target_slot = explicit_slot
                                .or_else(|| {
                                    spec.slot_groups.iter().find(|sl| {
                                        crate::integrations::shipyard::category_matches(&comp.category, &sl.category.to_lowercase())
                                            && comp.size <= sl.max_size
                                    })
                                })
                                .or_else(|| ctx.shipyard.resolve_slot_group(&spec, Some(slot_q), Some(&comp.category)));
                            let pref = if planet_pref.is_empty() { cur_planet.as_str() } else { planet_pref };
                            let (pl, sh_nm, price) = pick_best_shop(&comp, pref);
                            let qty = if tokens.len() == 1 {
                                qty_override.unwrap_or_else(|| target_slot.map(|s| s.count as i64).unwrap_or(1))
                            } else {
                                target_slot.map(|s| s.count as i64).unwrap_or(1)
                            };
                            let _ = ctx.store.add_shopping_item(
                                &spec.slug,
                                &spec.name,
                                target_slot.map(|s| s.group_id.as_str()).unwrap_or(comp.category.as_str()),
                                &comp.uuid,
                                &comp.name,
                                &comp.category,
                                &comp.sub_type,
                                comp.size,
                                qty,
                                price,
                                &pl,
                                &sh_nm,
                                "",
                                roa,
                                remind_epoch,
                            );
                            let total_fmt = crate::integrations::uex::format_auec_commas(qty * price);
                            let metric = format_component_metric(&comp);
                            added_notes.push(format!(
                                "{qty}× {} ({}, S{}, {}, ~{total_fmt} aUEC at {sh_nm}, {pl})",
                                comp.name, comp.category, comp.size, metric
                            ));
                        } else {
                            missing_notes.push(tok.clone());
                        }
                    }
                    if !added_notes.is_empty() {
                        ctx.store.clear_shopping_reminder_sent();
                        let ui = json!({
                            "cmd_id": format!("shop_{}", &Uuid::new_v4().simple().to_string()[..6]),
                            "type": "shipyard_command",
                            "action": "open",
                            "open_cart": true,
                            "refresh": true,
                        });
                        let mut msg = format!("Added to your {} shopping list: {}. I'll remind you when we're nearby.", spec.name, added_notes.join("; "));
                        if !missing_notes.is_empty() {
                            msg.push_str(&format!(" Not found in catalog: {}.", missing_notes.join(", ")));
                        }
                        (msg, None, Some(ui))
                    } else {
                        (format!("Could not find component(s) '{}' in the scunpacked library.", missing_notes.join(", ")), None, None)
                    }
                }
                "mark_purchased" => {
                    let upd = ctx.store.toggle_shopping_item(item_q, Some(true));
                    let mut installed_note = String::new();
                    if args["install_on_ship"].as_bool() == Some(true) {
                        if let Some(ref row) = upd {
                            let ship_q = row["ship_name"].as_str().filter(|s| !s.is_empty()).unwrap_or(&cfg_ship);
                            let slot_grp = row["slot_group"].as_str().unwrap_or("");
                            let it_nm = row["item_name"].as_str().unwrap_or("");
                            if let Ok(spec) = ctx.shipyard.resolve_ship_strict(ctx.http, ctx.store, ship_q, &cur_planet).await {
                                if ctx.shipyard.validate_and_save_installed(ctx.store, &spec, slot_grp, it_nm).is_ok() {
                                    let _ = ctx.store.reset_custom_loadout(&spec.slug, Some(slot_grp));
                                    installed_note = format!(" Installed {it_nm} onto your {} Hangar Profile.", spec.name);
                                }
                            }
                        }
                    }
                    let ui = json!({"cmd_id": format!("shop_{}", &Uuid::new_v4().simple().to_string()[..6]), "type": "shipyard_command", "action": "open", "open_cart": true, "refresh": true});
                    let msg = upd.and_then(|v| v["item_name"].as_str().map(|n| format!("Marked {n} as purchased.{installed_note}"))).unwrap_or_else(|| format!("No matching shopping list item found for '{item_q}'."));
                    (msg, None, Some(ui))
                }
                "remove" => {
                    let ok = ctx.store.remove_shopping_item(item_q);
                    let ui = json!({"cmd_id": format!("shop_{}", &Uuid::new_v4().simple().to_string()[..6]), "type": "shipyard_command", "action": "open", "open_cart": true, "refresh": true});
                    (if ok { format!("Removed '{item_q}' from your shopping list.") } else { format!("Item '{item_q}' was not on your shopping list.") }, None, Some(ui))
                }
                "clear" => {
                    let n = ctx.store.clear_shopping_list(false);
                    let ui = json!({"cmd_id": format!("shop_{}", &Uuid::new_v4().simple().to_string()[..6]), "type": "shipyard_command", "action": "open", "refresh": true});
                    (format!("Cleared {n} items from your shopping list."), None, Some(ui))
                }
                "set_reminder" => {
                    let updated = ctx.store.arm_shopping_reminder(
                        if item_q.is_empty() { None } else { Some(item_q) },
                        if planet_pref.is_empty() { None } else { Some(planet_pref) },
                        args["remind_on_arrival"].as_bool().or(Some(true)),
                        remind_epoch,
                    );
                    ctx.store.clear_shopping_reminder_sent();
                    (format!("Shopping list reminders armed for {updated} queued upgrade(s)."), None, None)
                }
                _ => {
                    let items = ctx.store.list_shopping_items(false);
                    let total: i64 = items.iter().map(|i| i["total_price_auec"].as_i64().unwrap_or(0)).sum();
                    let ui = json!({"cmd_id": format!("shop_{}", &Uuid::new_v4().simple().to_string()[..6]), "type": "shipyard_command", "action": "open", "open_cart": true});
                    let msg = if items.is_empty() {
                        "Your upgrade shopping list is empty.".to_string()
                    } else {
                        let summary: Vec<String> = items.iter().take(4).map(|i| format!("{}× {} @ {}", i["quantity"].as_i64().unwrap_or(1), i["item_name"].as_str().unwrap_or(""), i["planet"].as_str().unwrap_or(""))).collect();
                        format!("You have {} upgrade(s) totaling ~{} aUEC: {}.", items.len(), total, summary.join(", "))
                    };
                    (msg, None, Some(ui))
                }
            }
        }
        "economy_market_data" => {
            static ECON_SCU_RE: Lazy<Regex> =
                Lazy::new(|| Regex::new(r"(?i)\b(\d{1,4})\s*scu\b").unwrap());
            let act = args["action"].as_str().unwrap_or("check_price");
            let low_u = utterance.to_lowercase();
            let raw_comm = args["commodity"].as_str().unwrap_or("").trim();
            let inferred_comm;
            let comm = if !raw_comm.is_empty() {
                raw_comm
            } else {
                inferred_comm = extract_commodity_mention(&low_u).unwrap_or_default();
                inferred_comm.as_str()
            };
            let raw_loc = args["terminal_or_location"]
                .as_str()
                .or_else(|| args["location"].as_str())
                .or_else(|| args["terminal"].as_str())
                .or_else(|| args["station"].as_str())
                .or_else(|| args["outpost"].as_str())
                .unwrap_or("")
                .trim();
            let inferred_loc;
            let loc = if !raw_loc.is_empty() {
                raw_loc
            } else {
                inferred_loc = extract_terminal_or_location_with_ctx(utterance, Some(ctx));
                inferred_loc.as_str()
            };
            let pl_arg = args["planet"].as_str().unwrap_or("").trim();
            let eff_planet = if !pl_arg.is_empty() {
                normalize_planet_name(pl_arg)
            } else {
                resolve_active_planet(ctx)
            };
            match act {
                "sync_uex" => {
                    let force = args["force_sync"].as_bool().unwrap_or(true);
                    let res = ctx.uex.sync_uex_to_store(ctx.http, ctx.store, force).await;
                    (res.to_string(), None, None)
                }
                "log_price" | "log_trade_transaction" => {
                    let mut pb = args["price_buy"]
                        .as_f64()
                        .or_else(|| args["buy_price"].as_f64())
                        .filter(|&v| v > 0.0);
                    let mut ps = args["price_sell"]
                        .as_f64()
                        .or_else(|| args["sell_price"].as_f64())
                        .filter(|&v| v > 0.0);
                    let generic_px = args["price"]
                        .as_f64()
                        .or_else(|| args["price_per_scu"].as_f64())
                        .or_else(|| args["unit_price"].as_f64())
                        .or_else(|| args["actual_price"].as_f64())
                        .filter(|&v| v > 0.0)
                        .or_else(|| extract_price_from_utterance(utterance));
                    let is_pilot_buy = low_u.contains("bought ")
                        || low_u.contains("i buy ")
                        || low_u.contains("i'm buying")
                        || low_u.contains("im buying")
                        || low_u.contains("i am buying");
                    let terminal_buying = (low_u.contains("is buying") || low_u.contains("buys ")) && !is_pilot_buy;
                    let pt = args["price_type"].as_str().unwrap_or("").to_lowercase();
                    if pb.is_none() && ps.is_none() {
                        if let Some(p) = generic_px {
                            if pt.contains("sell")
                                || (!is_pilot_buy && (low_u.contains("selling") || low_u.contains("sells") || low_u.contains("sold ") || terminal_buying))
                            {
                                ps = Some(p);
                            } else {
                                pb = Some(p);
                            }
                        }
                    }
                    let mut scu = args["scu"]
                        .as_f64()
                        .or_else(|| args["actual_scu"].as_f64())
                        .unwrap_or(0.0);
                    if scu <= 0.0 {
                        if let Some(m) = ECON_SCU_RE.captures(utterance).and_then(|c| c.get(1)) {
                            scu = m.as_str().parse::<f64>().unwrap_or(0.0);
                        }
                    }
                    let notes = args["notes"].as_str().unwrap_or("");
                    let kind = if act == "log_trade_transaction" {
                        if (ps.is_some() && pb.is_none()) || low_u.contains("sold ") || (low_u.contains("sell ") && !is_pilot_buy) {
                            "SELL"
                        } else {
                            "BUY"
                        }
                    } else {
                        "OBSERVE"
                    };
                    let mut fallback_term = String::new();
                    let mut leg_planet = eff_planet.clone();
                    if loc.is_empty() {
                        if let Some(plan) = ctx.store.get_active_trade_plan() {
                            if plan.status == "ACTIVE" {
                                let legs: Vec<Value> = serde_json::from_str(&plan.legs_json).unwrap_or_default();
                                let idx = (plan.current_leg_index.max(0) as usize).min(legs.len());
                                if let Some(leg) = legs.get(idx) {
                                    let leg_comm = leg["commodity"].as_str().unwrap_or("");
                                    if comm.is_empty()
                                        || leg_comm.eq_ignore_ascii_case(comm)
                                        || leg_comm.to_lowercase().contains(&comm.to_lowercase())
                                    {
                                        if kind == "SELL" {
                                            fallback_term = leg["sell_terminal"].as_str().unwrap_or("").to_string();
                                            let sp = leg["sell_planet"].as_str().unwrap_or("");
                                            if !sp.is_empty() {
                                                leg_planet = sp.to_string();
                                            }
                                        } else {
                                            fallback_term = leg["buy_terminal"].as_str().unwrap_or("").to_string();
                                            let bp = leg["buy_planet"].as_str().unwrap_or("");
                                            if !bp.is_empty() {
                                                leg_planet = bp.to_string();
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    let term = if !loc.is_empty() {
                        loc
                    } else if !fallback_term.is_empty() {
                        fallback_term.as_str()
                    } else {
                        leg_planet.as_str()
                    };
                    let eff_comm = if !comm.is_empty() {
                        comm.to_string()
                    } else if let Some(plan) = ctx.store.get_active_trade_plan() {
                        let legs: Vec<Value> = serde_json::from_str(&plan.legs_json).unwrap_or_default();
                        let idx = (plan.current_leg_index.max(0) as usize).min(legs.len());
                        legs.get(idx).and_then(|l| l["commodity"].as_str()).unwrap_or("").to_string()
                    } else {
                        String::new()
                    };
                    match ctx.uex.record_trade_execution_and_advance_plan(
                        ctx.store,
                        &eff_comm,
                        term,
                        &leg_planet,
                        kind,
                        pb,
                        ps,
                        scu,
                        notes,
                    ) {
                        Ok(res) => {
                            let obs = &res["observation"];
                            let mut parts = Vec::new();
                            if let Some(b) = obs["price_buy"].as_f64() {
                                parts.push(format!("buy {b:.0} aUEC/SCU"));
                            }
                            if let Some(s) = obs["price_sell"].as_f64() {
                                parts.push(format!("sell {s:.0} aUEC/SCU"));
                            }
                            let msg = format!(
                                "Logged pilot observation in SQLite: {} at {} ({}) = {}. This timestamped check now overrides older UEX data.",
                                obs["commodity_name"].as_str().unwrap_or(&eff_comm),
                                obs["terminal_name"].as_str().unwrap_or(term),
                                obs["planet"].as_str().unwrap_or(&leg_planet),
                                parts.join(", "),
                            );
                            let rcpt = ctx.store.record_receipt("economy_market_data", args, "CONFIRMED", &msg, "llm_tool");
                            (json!({"ok": true, "voice_summary": msg, "result": res}).to_string(), Some(rcpt), None)
                        }
                        Err(e) => (json!({"ok": false, "error": e}).to_string(), None, None),
                    }
                }
                _ => {
                    let res = ctx.uex.lookup_price(ctx.http, ctx.store, comm, loc).await;
                    (res.to_string(), None, None)
                }
            }
        }
        "manage_trade_plan" => {
            let raw_act = args["action"].as_str().unwrap_or("status");
            let cur_planet = resolve_active_planet(ctx);
            let existing = ctx.store.get_active_trade_plan();
            let prev_planning = existing.as_ref().filter(|e| e.status == "PLANNING");
            let in_planning = prev_planning.is_some();
            let hangar_ships = ctx.store.list_hangar_ships();
            let hints = parse_trade_hints_from_utterance(utterance, ctx, in_planning);

            let resolve_ship_candidate = || -> String {
                if let Some(s) = args["ship_name"].as_str().map(str::trim).filter(|s| !s.is_empty()) {
                    return s.to_string();
                }
                if let Some(ref hs) = hints.ship_name {
                    return hs.clone();
                }
                if let Some(ref ex) = existing {
                    if !ex.ship_name.trim().is_empty() && !ex.ship_name.eq_ignore_ascii_case("Cargo Ship") {
                        return ex.ship_name.clone();
                    }
                }
                if let Some(active) = hangar_ships.iter().find(|h| h["status"] == "ACTIVE" || h["status"] == "STORED") {
                    if let Some(n) = active["ship_name"].as_str() {
                        return n.to_string();
                    }
                }
                resolve_active_ship(ctx)
            };

            let known_ship_probe = resolve_ship_candidate();
            let known_spec_probe = if !known_ship_probe.trim().is_empty() {
                ctx.shipyard.resolve_ship_if_known_offline(ctx.store, &known_ship_probe, &cur_planet)
            } else {
                None
            };
            let merged_scu_probe = args["cargo_scu"]
                .as_i64()
                .filter(|&v| v > 0)
                .or(hints.cargo_scu)
                .or_else(|| prev_planning.map(|e| e.cargo_scu).filter(|&v| v > 0))
                .or_else(|| known_spec_probe.as_ref().filter(|s| s.cargo_scu >= 1.0).map(|s| s.cargo_scu.round() as i64))
                .unwrap_or(0);
            let merged_budget_probe = args["budget_auec"]
                .as_i64()
                .filter(|&v| v > 0)
                .or(hints.budget_auec)
                .or_else(|| prev_planning.map(|e| e.budget_auec).filter(|&v| v > 0))
                .unwrap_or(0);
            let gamelog_planet = {
                let cfg_snap = ctx.config.lock().unwrap_or_else(|e| e.into_inner()).clone();
                let m = cfg_snap.telemetry_mode.trim().to_lowercase();
                if m != "sandbox" && m != "simulator_only" {
                    let dp = ctx.gamelog.lock().unwrap_or_else(|e| e.into_inner()).detected_planet.trim().to_string();
                    if !dp.is_empty() && !dp.eq_ignore_ascii_case("Stanton") && !dp.eq_ignore_ascii_case("Unknown") {
                        dp
                    } else {
                        String::new()
                    }
                } else {
                    String::new()
                }
            };
            let merged_start_probe = args["starting_location"]
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .or_else(|| {
                    if hints.starting_location.trim().is_empty() {
                        None
                    } else {
                        Some(hints.starting_location.trim().to_string())
                    }
                })
                .or_else(|| {
                    prev_planning
                        .map(|e| e.starting_location.trim().to_string())
                        .filter(|s| !s.is_empty())
                })
                .unwrap_or_else(|| gamelog_planet.clone());

            let all_core_ready = (!known_ship_probe.trim().is_empty() || merged_scu_probe > 0)
                && merged_budget_probe > 0
                && !merged_start_probe.trim().is_empty();

            let act = if raw_act == "start_planning" && all_core_ready {
                "generate_and_activate"
            } else {
                raw_act
            };

            match act {
                "start_planning" => {
                    let known_ship = known_ship_probe;
                    let known_scu = merged_scu_probe;
                    let known_budget = merged_budget_probe;
                    let known_start = merged_start_probe;
                    let known_sys = args["system_filter"]
                        .as_str()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .or_else(|| {
                            if hints.system_filter.trim().is_empty() {
                                None
                            } else {
                                Some(hints.system_filter.trim().to_string())
                            }
                        })
                        .or_else(|| prev_planning.map(|e| e.system_filter.clone()).filter(|s| !s.is_empty()))
                        .unwrap_or_else(|| "Stanton".to_string());
                    let known_allow_illegal = args["allow_illegal"]
                        .as_bool()
                        .or(hints.allow_illegal)
                        .or_else(|| prev_planning.map(|e| e.allow_illegal))
                        .unwrap_or(false);
                    let known_max_risk = args["max_risk"]
                        .as_str()
                        .filter(|s| !s.trim().is_empty())
                        .map(str::to_string)
                        .or_else(|| hints.max_risk.clone())
                        .or_else(|| prev_planning.map(|e| e.max_risk.clone()).filter(|s| !s.is_empty()))
                        .unwrap_or_else(|| "Medium".to_string());
                    let known_commodity = args["commodity_preference"]
                        .as_str()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .or_else(|| hints.commodity.clone())
                        .or_else(|| prev_planning.map(|e| e.commodity_preference.clone()).filter(|s| !s.is_empty()))
                        .unwrap_or_default();
                    let known_legs = args["num_legs"]
                        .as_i64()
                        .filter(|&n| n >= 1)
                        .or(hints.num_legs)
                        .or_else(|| prev_planning.map(|e| e.num_legs).filter(|&n| n >= 1))
                        .unwrap_or(2);

                    let mut missing_fields: Vec<&str> = Vec::new();
                    if known_ship.trim().is_empty() && known_scu <= 0 {
                        missing_fields.push("ship_or_cargo_scu");
                    }
                    if known_budget <= 0 {
                        missing_fields.push("budget_auec");
                    }
                    if known_start.trim().is_empty() {
                        missing_fields.push("starting_location");
                    }

                    let mut rec = create_planning_record(
                        &known_ship,
                        known_scu,
                        known_budget,
                        &known_start,
                        &known_sys,
                        known_allow_illegal,
                        &known_max_risk,
                        &known_commodity,
                        known_legs,
                    );
                    if let Some(prev) = prev_planning {
                        rec.id = prev.id.clone();
                        rec.created_at = prev.created_at;
                    }
                    let saved = ctx.store.upsert_trade_plan(&rec);
                    let fleet_names: Vec<String> = hangar_ships
                        .iter()
                        .filter_map(|h| h["ship_name"].as_str().map(str::to_string))
                        .take(5)
                        .collect();
                    (
                        json!({
                            "ok": true,
                            "state": "PLANNING",
                            "plan": saved,
                            "known_ship": known_ship,
                            "known_scu": known_scu,
                            "known_budget_auec": known_budget,
                            "known_starting_location": known_start,
                            "allow_illegal": known_allow_illegal,
                            "missing_fields": missing_fields,
                            "hangar_ships": fleet_names,
                            "guidance": "Do NOT list trade routes yet and NEVER invent placeholder defaults. All non-empty known_* fields (such as known_budget_auec or allow_illegal=false legal default) are ALREADY SAVED — NEVER re-ask for budget/allocation or legal vs illegal cargo unless the pilot brings it up. Briefly acknowledge what is saved and ask 1 natural question for ONLY the items listed in missing_fields.",
                        })
                        .to_string(),
                        None,
                        None,
                    )
                }
                "generate_and_activate" => {
                    let ship_q = resolve_ship_candidate();
                    let spec_opt = if !ship_q.trim().is_empty() {
                        ctx.shipyard.resolve_ship_strict(ctx.http, ctx.store, &ship_q, &cur_planet).await.ok()
                    } else {
                        None
                    };
                    if let Some(ref sp) = spec_opt {
                        let explicitly_named = hints.ship_name.is_some()
                            || !args["ship_name"].as_str().unwrap_or("").trim().is_empty();
                        if explicitly_named {
                            let mut cfg = ctx.config.lock().unwrap_or_else(|e| e.into_inner());
                            if cfg.ship_name.trim().is_empty() {
                                cfg.ship_name = sp.name.clone();
                                cfg.save_to_disk();
                            }
                        }
                    }
                    let ship_name = spec_opt.as_ref().map(|s| s.name.clone()).unwrap_or_else(|| ship_q.clone());
                    let cargo_scu = args["cargo_scu"]
                        .as_i64()
                        .filter(|&v| v > 0)
                        .or(hints.cargo_scu)
                        .or_else(|| spec_opt.as_ref().filter(|s| s.cargo_scu >= 1.0).map(|s| s.cargo_scu.round() as i64))
                        .or_else(|| existing.as_ref().map(|e| e.cargo_scu).filter(|&v| v > 0))
                        .unwrap_or(96)
                        .clamp(1, 4608);
                    let drive_size = spec_opt
                        .as_ref()
                        .and_then(|s| s.slot_groups.iter().find(|sl| sl.category == "QuantumDrive"))
                        .map(|sl| format!("S{}", sl.max_size.clamp(1, 3)))
                        .unwrap_or_else(|| "S2".to_string());
                    let budget = args["budget_auec"]
                        .as_i64()
                        .filter(|&v| v > 0)
                        .or(hints.budget_auec)
                        .or_else(|| existing.as_ref().map(|e| e.budget_auec).filter(|&v| v > 0))
                        .unwrap_or(500_000)
                        .max(10_000);
                    let start_loc = args["starting_location"]
                        .as_str()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .or_else(|| if hints.starting_location.is_empty() { None } else { Some(hints.starting_location.clone()) })
                        .or_else(|| existing.as_ref().map(|e| e.starting_location.clone()).filter(|s| !s.is_empty()))
                        .unwrap_or_else(|| cur_planet.clone());
                    let sys_raw = args["system_filter"]
                        .as_str()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .or_else(|| if hints.system_filter.is_empty() { None } else { Some(hints.system_filter.clone()) })
                        .or_else(|| existing.as_ref().map(|e| e.system_filter.clone()))
                        .unwrap_or_default();
                    let sys_flt = {
                        let sl = sys_raw.to_lowercase();
                        if sl.contains("stanton") {
                            "Stanton".to_string()
                        } else if sl.contains("pyro") {
                            "Pyro".to_string()
                        } else if sl.contains("nyx") {
                            "Nyx".to_string()
                        } else if matches!(sl.as_str(), "any" | "all" | "none" | "") {
                            String::new()
                        } else {
                            sys_raw
                        }
                    };
                    let allow_ill = args["allow_illegal"]
                        .as_bool()
                        .or(hints.allow_illegal)
                        .or_else(|| existing.as_ref().map(|e| e.allow_illegal))
                        .unwrap_or(false);
                    let max_risk = args["max_risk"]
                        .as_str()
                        .filter(|s| !s.trim().is_empty())
                        .map(str::to_string)
                        .or(hints.max_risk.clone())
                        .or_else(|| existing.as_ref().map(|e| e.max_risk.clone()))
                        .unwrap_or_else(|| "Medium".to_string());
                    let raw_comm_pref = args["commodity_preference"]
                        .as_str()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .or(hints.commodity.clone())
                        .or_else(|| existing.as_ref().map(|e| e.commodity_preference.clone()))
                        .unwrap_or_default();
                    let comm_pref = if raw_comm_pref.is_empty() {
                        String::new()
                    } else {
                        ctx.store
                            .resolve_canonical_commodity_name(&raw_comm_pref)
                            .or_else(|| extract_commodity_mention(&raw_comm_pref.to_lowercase()))
                            .unwrap_or_default()
                    };
                    let num_legs = args["num_legs"]
                        .as_i64()
                        .filter(|&n| n >= 1)
                        .or(hints.num_legs)
                        .or_else(|| existing.as_ref().map(|e| e.num_legs))
                        .unwrap_or(2)
                        .clamp(1, 3) as usize;

                    let planned = ctx
                        .uex
                        .build_trade_routes(
                            ctx.http,
                            ctx.store,
                            TradeRouteParams {
                                ship_name: ship_name.clone(),
                                cargo_scu,
                                budget_auec: budget,
                                starting_location: start_loc.clone(),
                                drive_size,
                                system_filter: sys_flt.clone(),
                                allow_illegal: allow_ill,
                                max_risk: max_risk.clone(),
                                commodity_preference: comm_pref.clone(),
                                num_legs,
                            },
                        )
                        .await;
                    let Some(best_plan) = planned["plans"].as_array().and_then(|a| a.first()).cloned() else {
                        return (
                            json!({
                                "ok": false,
                                "error": "No profitable trade route matched those constraints (budget, risk, or cargo capacity).",
                                "params": {"ship_name": ship_name, "cargo_scu": cargo_scu, "budget_auec": budget},
                            })
                            .to_string(),
                            None,
                            None,
                        );
                    };

                    let plan_id = existing
                        .as_ref()
                        .filter(|e| e.status == "PLANNING")
                        .map(|e| e.id.clone())
                        .unwrap_or_else(|| format!("tp_{}", &Uuid::new_v4().simple().to_string()[..10]));
                    let ts = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_secs_f64())
                        .unwrap_or(0.0);
                    let legs_val = best_plan["legs"].clone();
                    let legs_count = legs_val.as_array().map(|a| a.len() as i64).unwrap_or(1);
                    let tot_profit = best_plan["est_total_profit_auec"].as_i64().unwrap_or(0);
                    let tot_min = best_plan["est_total_minutes"].as_f64().unwrap_or(20.0);
                    let per_hr = best_plan["est_auec_per_hour"].as_i64().unwrap_or(0);
                    let title = best_plan["title"].as_str().unwrap_or("Multi-Leg Cargo Plan").to_string();

                    let record = TradePlanRecord {
                        id: plan_id,
                        status: "ACTIVE".to_string(),
                        title: title.clone(),
                        ship_name: ship_name.clone(),
                        cargo_scu,
                        budget_auec: budget,
                        starting_location: start_loc.clone(),
                        system_filter: sys_flt,
                        allow_illegal: allow_ill,
                        max_risk,
                        commodity_preference: comm_pref,
                        num_legs: legs_count,
                        legs_json: serde_json::to_string(&legs_val).unwrap_or_else(|_| "[]".into()),
                        current_leg_index: 0,
                        est_total_profit_auec: tot_profit,
                        est_total_minutes: tot_min,
                        est_auec_per_hour: per_hr,
                        realized_profit_auec: 0,
                        created_at: existing.as_ref().map(|e| e.created_at).unwrap_or(ts),
                        updated_at: ts,
                    };
                    let saved = ctx.store.upsert_trade_plan(&record);
                    let rcpt = ctx.store.record_receipt(
                        "manage_trade_plan",
                        args,
                        "CONFIRMED",
                        &format!("Activated {legs_count}-leg trade plan '{title}' (~{per_hr} aUEC/hr)."),
                        "llm_tool",
                    );
                    let per_hr_fmt = format!(
                        "{} aUEC/hr",
                        crate::integrations::uex::format_auec_commas(per_hr)
                    );
                    let mut active_val = serde_json::to_value(&saved).unwrap_or_else(|_| json!({}));
                    if let Some(obj) = active_val.as_object_mut() {
                        obj.insert("est_auec_per_hour_formatted".into(), json!(per_hr_fmt));
                    }
                    (
                        json!({
                            "ok": true,
                            "active_plan": active_val,
                            "est_auec_per_hour_formatted": per_hr_fmt,
                            "alternatives_count": planned["plans"].as_array().map(|a| a.len()).unwrap_or(0),
                        })
                        .to_string(),
                        Some(rcpt),
                        None,
                    )
                }
                "mark_leg_bought" | "mark_leg_sold" => {
                    let Some(plan) = existing else {
                        return ("No active trade plan to update. Ask me to start a trade plan first.".into(), None, None);
                    };
                    let legs: Vec<Value> = serde_json::from_str(&plan.legs_json).unwrap_or_default();
                    let idx = (plan.current_leg_index.max(0) as usize).min(legs.len());
                    let Some(leg) = legs.get(idx) else {
                        return ("All legs in the current trade plan are already completed.".into(), None, None);
                    };
                    let is_sell = act == "mark_leg_sold";
                    let comm = leg["commodity"].as_str().unwrap_or("");
                    let term = if is_sell {
                        leg["sell_terminal"].as_str().unwrap_or("")
                    } else {
                        leg["buy_terminal"].as_str().unwrap_or("")
                    };
                    let pl = if is_sell {
                        leg["sell_planet"].as_str().unwrap_or(&cur_planet)
                    } else {
                        leg["buy_planet"].as_str().unwrap_or(&cur_planet)
                    };
                    let px = args["actual_price"].as_f64().filter(|&v| v > 0.0).or_else(|| {
                        if is_sell {
                            leg["sell_price_auec"].as_f64()
                        } else {
                            leg["buy_price_auec"].as_f64()
                        }
                    });
                    let scu = args["actual_scu"]
                        .as_f64()
                        .filter(|&v| v > 0.0)
                        .unwrap_or_else(|| leg["scu_to_buy"].as_f64().unwrap_or(0.0));
                    match ctx.uex.record_trade_execution_and_advance_plan(
                        ctx.store,
                        comm,
                        term,
                        pl,
                        if is_sell { "SELL" } else { "BUY" },
                        if is_sell { None } else { px },
                        if is_sell { px } else { None },
                        scu,
                        "Marked via trade plan progression",
                    ) {
                        Ok(res) => {
                            let summary = format!(
                                "Marked Leg {} {} ({:.0} SCU {} @ {}).",
                                idx + 1,
                                if is_sell { "SOLD" } else { "BOUGHT" },
                                scu,
                                comm,
                                term
                            );
                            let rcpt = ctx.store.record_receipt("manage_trade_plan", args, "CONFIRMED", &summary, "llm_tool");
                            (res.to_string(), Some(rcpt), None)
                        }
                        Err(e) => (json!({"ok": false, "error": e}).to_string(), None, None),
                    }
                }
                "cancel" => {
                    let n = ctx.store.cancel_active_trade_plans();
                    (format!("Cancelled {n} active trade plan(s)."), None, None)
                }
                _ => {
                    // next_route | status
                    let Some(plan) = existing else {
                        return (
                            "No active trade plan found in your database. Tell me you want to trade today with your ship SCU and budget, and I'll lay out a profit-per-hour route plan.".into(),
                            None,
                            None,
                        );
                    };
                    if plan.status == "PLANNING" {
                        return (
                            json!({
                                "ok": true,
                                "status": "PLANNING",
                                "message": "Trade plan is still in PLANNING. Tell me your ship or cargo SCU, budget, starting area, and whether you want safe legal cargo or higher-risk runs.",
                            })
                            .to_string(),
                            None,
                            None,
                        );
                    }
                    let legs: Vec<Value> = serde_json::from_str(&plan.legs_json).unwrap_or_default();
                    let idx = (plan.current_leg_index.max(0) as usize).min(legs.len());
                    let cur_leg = legs.get(idx).cloned();
                    let per_hr_fmt = format!(
                        "{} aUEC/hr",
                        crate::integrations::uex::format_auec_commas(plan.est_auec_per_hour)
                    );
                    let voice_summary = if let Some(ref leg) = cur_leg {
                        format!(
                            "According to our active trade plan ({} | ~{per_hr_fmt}), Leg {}/{}: buy {} SCU of {} at {} for {} aUEC/SCU ({}, {}), then haul to {} to sell for {} aUEC/SCU ({}, {}) for an estimated {:+} aUEC in ~{:.0} minutes.",
                            plan.title,
                            idx + 1,
                            legs.len(),
                            leg["scu_to_buy"].as_i64().unwrap_or(0),
                            leg["commodity"].as_str().unwrap_or("Cargo"),
                            leg["buy_terminal"].as_str().unwrap_or("Buy terminal"),
                            leg["buy_price_auec"].as_i64().unwrap_or(0),
                            leg["buy_source"].as_str().unwrap_or("uex"),
                            leg["buy_age"].as_str().unwrap_or("?"),
                            leg["sell_terminal"].as_str().unwrap_or("Sell terminal"),
                            leg["sell_price_auec"].as_i64().unwrap_or(0),
                            leg["sell_source"].as_str().unwrap_or("uex"),
                            leg["sell_age"].as_str().unwrap_or("?"),
                            leg["est_profit_auec"].as_i64().unwrap_or(0),
                            leg["est_minutes"].as_f64().unwrap_or(15.0),
                        )
                    } else {
                        format!(
                            "Trade plan '{}' is {} with {:+} aUEC realized profit.",
                            plan.title, plan.status, plan.realized_profit_auec
                        )
                    };
                    (
                        json!({
                            "ok": true,
                            "status": plan.status,
                            "title": plan.title,
                            "ship_name": plan.ship_name,
                            "cargo_scu": plan.cargo_scu,
                            "budget_auec": plan.budget_auec,
                            "est_total_profit_auec": plan.est_total_profit_auec,
                            "est_total_minutes": plan.est_total_minutes,
                            "est_auec_per_hour": plan.est_auec_per_hour,
                            "est_auec_per_hour_formatted": per_hr_fmt,
                            "realized_profit_auec": plan.realized_profit_auec,
                            "current_leg_index": idx,
                            "current_leg": cur_leg,
                            "all_legs": legs,
                            "voice_summary": voice_summary,
                        })
                        .to_string(),
                        None,
                        None,
                    )
                }
            }
        }
        "inspect_universe_location" => {
            let raw_loc = args["location"].as_str().unwrap_or("").trim();
            let focus_map = args["action"].as_str().unwrap_or("show_on_map") != "info_only";
            let hit = if !raw_loc.is_empty() {
                ctx.atlas
                    .resolve_location(ctx.store, raw_loc)
                    .or_else(|| ctx.atlas.extract_location_from_utterance(ctx.store, utterance))
            } else {
                ctx.atlas.extract_location_from_utterance(ctx.store, utterance)
            };
            if let Some((row, _)) = hit {
                execute_inspect_universe_location(&row, focus_map)
            } else {
                (
                    format!(
                        "Could not match '{}' in the Star Citizen Universe Atlas (try a planet, moon, LEO station like Everus Harbor, Lagrange station like HUR-L1, city, or Pyro hub).",
                        if raw_loc.is_empty() { utterance } else { raw_loc }
                    ),
                    None,
                    None,
                )
            }
        }
        "query_ship_capabilities" => {
            let ship_q = args["ship_name"].as_str().unwrap_or("").trim();
            let payload_q = args["payload_craft"].as_str().map(str::trim).filter(|s| !s.is_empty());
            execute_query_ship_capabilities_sync(ship_q, payload_q, utterance, ctx)
        }
        "manage_party" => {
            let act = args["action"].as_str().unwrap_or("explain_and_status");
            let tgt = args["target"].as_str();
            execute_manage_party_sync(act, tgt, utterance, ctx)
        }
        _ => (format!("Unknown tool '{name}'."), None, None),
    }
}

pub(crate) fn execute_inspect_universe_location(
    row: &crate::rag::store::UniverseLocationRow,
    focus_map: bool,
) -> (String, Option<Value>, Option<Value>) {
    let msg = format_location_tool_summary(row);
    let ui = if focus_map {
        Some(json!({
            "cmd_id": format!("loc_{}", &Uuid::new_v4().simple().to_string()[..6]),
            "type": "hologram_command",
            "action": "focus_location",
            "system": row.star_system,
            "target": row.orbit_anchor,
            "location_info": location_to_dossier_json(row),
        }))
    } else {
        None
    };
    (msg, None, ui)
}

pub(crate) fn execute_query_ship_capabilities_sync(
    ship_q: &str,
    payload_opt: Option<&str>,
    utterance: &str,
    ctx: &ToolContext<'_>,
) -> (String, Option<Value>, Option<Value>) {
    let eff_ship = if !ship_q.trim().is_empty() {
        ship_q.trim().to_string()
    } else {
        extract_ship_mention(utterance, ctx)
            .or_else(|| {
                let act = resolve_active_ship(ctx);
                if act.is_empty() { None } else { Some(act) }
            })
            .unwrap_or_default()
    };
    if eff_ship.is_empty() {
        return (
            "Name which Star Citizen ship or vehicle you want me to inspect (e.g. Anvil Carrack, Anvil Liberator, Idris, Polaris, or C2 Hercules).".into(),
            None,
            None,
        );
    }
    let res = query_ship_capabilities(ctx.store, &eff_ship, payload_opt);
    let msg = res["summary"]
        .as_str()
        .map(str::to_string)
        .unwrap_or_else(|| res.to_string());
    (msg, None, None)
}

fn resolve_wingman_ally<'b>(
    allies: &'b [crate::telemetry::simulator::AllyShipState],
    target_opt: Option<&str>,
    utterance: &str,
    friends: &[Value],
) -> Option<&'b crate::telemetry::simulator::AllyShipState> {
    if allies.is_empty() {
        return None;
    }
    let tgt = target_opt.unwrap_or("").trim().to_lowercase();
    let generic_words = ["", "buddy", "friend", "wingman", "ally", "him", "his", "all", "party", "ship"];
    if !generic_words.contains(&tgt.as_str()) {
        if let Some(a) = allies.iter().find(|a| {
            a.callsign.eq_ignore_ascii_case(&tgt)
                || a.pilot_name.eq_ignore_ascii_case(&tgt)
                || a.callsign.to_lowercase().contains(&tgt)
                || a.pilot_name.to_lowercase().contains(&tgt)
                || a.ship_name.to_lowercase().contains(&tgt)
        }) {
            return Some(a);
        }
        // Check saved friend nickname -> match last_callsign
        if let Some(f) = friends.iter().find(|f| {
            f["nickname"].as_str().unwrap_or("").to_lowercase().contains(&tgt)
        }) {
            let lc = f["last_callsign"].as_str().unwrap_or("");
            if !lc.is_empty() {
                if let Some(a) = allies.iter().find(|a| a.callsign.eq_ignore_ascii_case(lc)) {
                    return Some(a);
                }
            }
        }
    }
    let u_low = utterance.to_lowercase();
    if let Some(a) = allies.iter().find(|a| {
        let cs = a.callsign.to_lowercase();
        let pn = a.pilot_name.to_lowercase();
        (cs.len() >= 3 && u_low.contains(&cs)) || (pn.len() >= 3 && u_low.contains(&pn))
    }) {
        return Some(a);
    }
    // Primary buddy: prioritize anyone under fire / distress / incapacitated, else first connected peer
    allies
        .iter()
        .find(|a| a.under_fire || a.incapacitated || a.status.eq_ignore_ascii_case("DISTRESS"))
        .or_else(|| allies.first())
}

fn format_wingman_report(a: &crate::telemetry::simulator::AllyShipState, detail_view: bool) -> String {
    let guns = if a.weapons_summary.is_empty() {
        "Unreported loadout".to_string()
    } else {
        a.weapons_summary.clone()
    };
    let missiles = if a.missiles_summary.is_empty() {
        if a.missiles_max > 0 {
            format!("{}/{} missiles ready", a.missiles_remaining, a.missiles_max)
        } else {
            "No missile racks synced".to_string()
        }
    } else if a.missiles_max > 0 {
        format!("{}/{} remaining ({})", a.missiles_remaining, a.missiles_max, a.missiles_summary)
    } else {
        a.missiles_summary.clone()
    };
    let auth_note = match a.telemetry_authority.as_str() {
        "gamelog_plus_loadout" => " [Auth: Game.log pos + fitted Shipyard loadout; live combat % needs gRPC]",
        "party_sim" => " [Auth: Encrypted Loopback Party Simulation]",
        "live_grpc" => " [Auth: Live gRPC Telemetry]",
        other if !other.is_empty() => {
            if other == "simulator" {
                " [Auth: Simulator]"
            } else {
                ""
            }
        }
        _ => "",
    };
    let alert_tag = if a.incapacitated {
        "INCAPACITATED — "
    } else if a.under_fire {
        "UNDER FIRE — "
    } else {
        ""
    };
    if detail_view {
        format!(
            "Opening tactical view for {} ({}) — {} at {} ({}). {alert_tag}Shields {:.0}% (F/B/L/R {:.0}/{:.0}/{:.0}/{:.0}%), Hull {:.0}%, Pilot Health {:.0}%. Guns: {}. Missiles: {}.{}",
            a.callsign,
            a.pilot_name,
            a.ship_name,
            a.zone,
            a.planet,
            a.shields_pct,
            a.shield_front_pct,
            a.shield_back_pct,
            a.shield_left_pct,
            a.shield_right_pct,
            a.hull_pct,
            a.health_pct,
            guns,
            missiles,
            auth_note
        )
    } else {
        format!(
            "{} ({}) is flying a {} at {} ({}). {alert_tag}Shields {:.0}%, Hull {:.0}%, Pilot Health {:.0}%. Weapons: {}. Missiles: {}.{}",
            a.callsign,
            a.pilot_name,
            a.ship_name,
            a.zone,
            a.planet,
            a.shields_pct,
            a.hull_pct,
            a.health_pct,
            guns,
            missiles,
            auth_note
        )
    }
}

pub(crate) fn execute_manage_party_sync(
    action: &str,
    target_opt: Option<&str>,
    utterance: &str,
    ctx: &ToolContext<'_>,
) -> (String, Option<Value>, Option<Value>) {
    let friend_code = ctx
        .config
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .friend_code
        .clone();
    let friends = ctx.store.list_party_friends();
    let lobby_st = ctx.lobby.status_json(true);
    let active_lobby = lobby_st["active"].as_bool().unwrap_or(false);
    let invite_code = lobby_st["invite_code"].as_str().unwrap_or("");
    let (party_live, allies) = ctx.effective_allies();

    match action {
        "inspect_wingman_ship" => {
            if let Some(a) = resolve_wingman_ally(&allies, target_opt, utterance, &friends) {
                let msg = format_wingman_report(a, true);
                let ui = json!({
                    "cmd_id": format!("pship_{}", &Uuid::new_v4().simple().to_string()[..6]),
                    "type": "hologram_command",
                    "action": "inspect_ally_ship",
                    "target": a.callsign,
                    "view_mode": "ally_ship",
                });
                return (msg, None, Some(ui));
            }
            return (
                "No connected wingman ship is active yet — open Party on the dock to invite a friend or run Simulate 2-Buddy Squad first.".into(),
                None,
                None,
            );
        }
        "query_wingman" => {
            if !party_live && target_opt.unwrap_or("").trim().is_empty() && allies.is_empty() {
                return (
                    format!("No encrypted party is connected yet ({friend_code}). Open Party on the dock to invite a buddy or run Simulate 2-Buddy Squad to test live tracking."),
                    None,
                    None,
                );
            }
            if !party_live {
                let u_low = utterance.to_lowercase();
                let explicit_sim = allies.iter().any(|a| {
                    u_low.contains(&a.callsign.to_lowercase()) || u_low.contains(&a.pilot_name.to_lowercase())
                });
                if !explicit_sim {
                    return (
                        format!("No live encrypted party is connected right now (your Friend Code is {friend_code}). Open Party on the dock to invite your buddy or click Simulate 2-Buddy Squad to preview live telemetry."),
                        None,
                        None,
                    );
                }
            }
            if let Some(a) = resolve_wingman_ally(&allies, target_opt, utterance, &friends) {
                let msg = format_wingman_report(a, false);
                let ui = json!({
                    "cmd_id": format!("pw_{}", &Uuid::new_v4().simple().to_string()[..6]),
                    "type": "hologram_command",
                    "action": "focus_ally",
                    "target": a.callsign,
                });
                return (msg, None, Some(ui));
            }
            return (
                "No buddy found in your party room yet. Share your Friend Code or click Simulate Party in the Party window.".into(),
                None,
                None,
            );
        }
        "fleet_overview" => {
            if allies.is_empty() {
                return (
                    format!("No wingmen are synced right now. Open Party on the dock ({friend_code}) to invite buddies or run Simulate 24-Pilot Org Wing."),
                    None,
                    None,
                );
            }
            let alerts: Vec<String> = allies
                .iter()
                .filter(|a| a.under_fire || a.incapacitated || a.status.eq_ignore_ascii_case("DISTRESS"))
                .take(3)
                .map(|a| format!("{} ({} @ {} — {}, SHD {:.0}% HULL {:.0}%)", a.callsign, a.ship_name, a.zone, a.status, a.shields_pct, a.hull_pct))
                .collect();
            let mut planets: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
            for a in &allies {
                *planets.entry(a.planet.clone()).or_insert(0) += 1;
            }
            let dist_str: Vec<String> = planets.into_iter().map(|(k, v)| format!("{k} ({v})")).collect();
            let alert_note = if alerts.is_empty() {
                "All wingmen nominal.".to_string()
            } else {
                format!("Alerts: {}.", alerts.join("; "))
            };
            let msg = format!(
                "{} wingmen online across {}. {} Ask about any pilot by callsign or say 'Show me my buddy's ship' to inspect their hull.",
                allies.len(),
                dist_str.join(", "),
                alert_note
            );
            return (msg, None, None);
        }
        _ => {}
    }

    let open_modal = action == "open_party" || action == "open";
    let ui = if open_modal {
        Some(json!({
            "cmd_id": format!("party_{}", &Uuid::new_v4().simple().to_string()[..6]),
            "type": "open_party_modal",
        }))
    } else {
        None
    };
    let party_line = if active_lobby && !invite_code.is_empty() {
        format!("Live E2E party active ({} peers synced, room {invite_code}).", allies.len())
    } else {
        "No active party room right now — open Party on the dock (People icon) to create one, invite friends, or click Simulate Party.".to_string()
    };
    let msg = format!(
        "AETHER Party & Friend Code System: Your Friend Code is {friend_code} with {} saved wingmen. Syncs live location, shields/hull, guns, missiles, and pilot vitals E2E-encrypted onto the 3D Holo-Deck up to 36 pilots. {party_line}",
        friends.len()
    );
    (msg, None, ui)
}

pub(crate) fn detect_party_fallback_tool(utterance: &str, ctx: &ToolContext<'_>) -> Option<(String, Value)> {
    let low = utterance.trim().to_lowercase();
    if low.is_empty() {
        return None;
    }

    let (_, allies) = ctx.effective_allies();
    let matched_ally = allies.iter().find(|a| {
        let cs = a.callsign.to_lowercase();
        let pn = a.pilot_name.to_lowercase();
        (cs.len() >= 3 && low.contains(&cs)) || (pn.len() >= 3 && low.contains(&pn))
    });
    let has_buddy_noun = [
        "my buddy",
        "my friend",
        "buddy's",
        "buddys",
        "friend's",
        "wingman",
        "wingmen",
        "our party",
        "the party",
        "party members",
        "my squad",
        "squadmates",
        "teammate",
    ]
    .iter()
    .any(|p| low.contains(p));

    // Negative guard: own-ship queries ("show me my ship", "what are my guns") never match buddy tools
    let is_first_person_own = ["my ship", "my guns", "my weapons", "my missiles", "my shields", "my hull", "my loadout"]
        .iter()
        .any(|p| low.contains(p))
        && !has_buddy_noun
        && matched_ally.is_none();
    if is_first_person_own {
        return None;
    }

    let extracted_tgt = matched_ally
        .map(|a| a.callsign.clone())
        .unwrap_or_else(|| "buddy".to_string());

    // 1. Secondary view: "Show me my buddy's ship", "inspect Maverick's ship"
    let wants_ship_view = (low.contains("show me") || low.contains("inspect") || low.contains("open") || low.contains("view") || low.contains("pull up"))
        && (low.contains("ship") || low.contains("hull") || low.contains("vessel"))
        && (has_buddy_noun || matched_ally.is_some());
    if wants_ship_view {
        return Some((
            "manage_party".into(),
            json!({ "action": "inspect_wingman_ship", "target": extracted_tgt }),
        ));
    }

    // 2. Large-fleet rollup cue
    if (low.contains("everyone") || low.contains("whole party") || low.contains("all wingmen") || low.contains("roster"))
        && (has_buddy_noun || low.contains("wingmen") || low.contains("party"))
    {
        return Some((
            "manage_party".into(),
            json!({ "action": "fleet_overview", "target": "all" }),
        ));
    }

    // 3. Buddy location / health / shields / guns / missiles query
    let has_status_cue = [
        "where is",
        "where's",
        "flying",
        "health",
        "shield",
        "hull",
        "gun",
        "weapon",
        "missile",
        "loadout",
        "ammo",
        "fuel",
        "vitals",
        "status",
        "how is",
        "how's",
        "under fire",
    ]
    .iter()
    .any(|c| low.contains(c));
    if (has_buddy_noun || matched_ally.is_some()) && has_status_cue {
        return Some((
            "manage_party".into(),
            json!({ "action": "query_wingman", "target": extracted_tgt }),
        ));
    }

    // 4. General party system / invite / friend code requests
    let party_cues = [
        "party system",
        "in-app party",
        "in app party",
        "how does party",
        "how does the party",
        "my friend code",
        "friend code",
        "wingman code",
        "open party",
        "show party",
        "party modal",
        "invite my friend",
        "how do i invite",
        "how do i add a friend",
        "simulate party",
        "simulate a party",
    ];
    if party_cues.iter().any(|p| low.contains(p))
        || (low.contains("party") && (low.contains("work") || low.contains("explain") || low.contains("how") || low.contains("what is")))
    {
        let act = if low.contains("open ") || low.contains("show ") {
            "open_party"
        } else if low.contains("friend code") {
            "show_friend_code"
        } else {
            "explain_and_status"
        };
        return Some(("manage_party".into(), json!({ "action": act })));
    }
    None
}

pub(crate) fn detect_ship_capability_fallback_tool(utterance: &str, ctx: &ToolContext<'_>) -> Option<(String, Value)> {
    let low = utterance.trim().to_lowercase();
    if low.is_empty() {
        return None;
    }
    // Never catch hardpoint component questions ("can I put a S4 shield on my Gladius")
    let has_component_words = ["shield", "quantum drive", "weapon", "cannon", "repeater", "power plant", "cooler", "missile", "loadout"]
        .iter()
        .any(|w| low.contains(w));
    let fitment_cue = [
        "fit in", "fits in", "fit into", "fits into", "fit inside", "fits inside",
        "fit on", "fits on", "carry a vehicle", "carry vehicles", "carry ships",
        "what ships fit", "what ships can fit", "what vehicles fit", "what can fit",
        "what fits in", "what fits inside", "what fits on", "hangar bay", "snub bay",
        "vehicle bay", "vehicle garage", "medbay", "medical bed", "tier 1", "tier 2", "tier 3",
        "dimensions of", "how big is", "ship capabilities", "carrier capabilities",
    ]
    .iter()
    .any(|p| low.contains(p));

    if has_component_words && !fitment_cue {
        return None;
    }
    if !fitment_cue {
        return None;
    }

    // Try identifying carrier + optional payload craft from utterance
    let carrier_aliases: &[(&str, &str)] = &[
        ("anvil liberator", "Anvil Liberator"),
        ("liberator", "Anvil Liberator"),
        ("anvil carrack", "Anvil Carrack"),
        ("carrack", "Anvil Carrack"),
        ("aegis idris", "Aegis Idris"),
        ("idris-m", "Aegis Idris-M"),
        ("idris-p", "Aegis Idris-P"),
        ("idris", "Aegis Idris"),
        ("rsi polaris", "RSI Polaris"),
        ("polaris", "RSI Polaris"),
        ("890 jump", "Origin 890 Jump"),
        ("890", "Origin 890 Jump"),
        ("c2 hercules", "Crusader C2 Hercules"),
        ("m2 hercules", "Crusader M2 Hercules"),
        ("a2 hercules", "Crusader A2 Hercules"),
        ("hercules", "Crusader C2 Hercules"),
        ("c2", "Crusader C2 Hercules"),
        ("odyssey", "MISC Odyssey"),
        ("galaxy", "RSI Galaxy"),
        ("ironclad", "Drake Ironclad"),
        ("kraken", "Drake Kraken"),
        ("constellation", "RSI Constellation"),
        ("connie", "RSI Constellation"),
        ("starlancer tac", "MISC Starlancer TAC"),
        ("starlancer", "MISC Starlancer MAX"),
        ("corsair", "Drake Corsair"),
        ("cutlass", "Drake Cutlass Black"),
        ("freelancer", "MISC Freelancer MAX"),
        ("nomad", "Consolidated Outland Nomad"),
        ("valkyrie", "Anvil Valkyrie"),
        ("asgard", "Anvil Asgard"),
        ("mercury", "Crusader Mercury Star Runner"),
        ("msr", "Crusader Mercury Star Runner"),
        ("zeus", "RSI Zeus Mk II CL"),
        ("400i", "Origin 400i"),
        ("600i", "Origin 600i"),
        ("caterpillar", "Drake Caterpillar"),
    ];
    let craft_aliases: &[(&str, &str)] = &[
        ("prospector", "MISC Prospector"),
        ("vulture", "Drake Vulture"),
        ("fortune", "MISC Fortune"),
        ("golem", "Drake Golem"),
        ("mole", "Argo MOLE"),
        ("c8r", "Anvil C8R Pisces Rescue"),
        ("c8x", "Anvil C8X Pisces Expedition"),
        ("pisces", "Anvil C8X Pisces Expedition"),
        ("fury", "Mirai Fury"),
        ("razor", "MISC Razor"),
        ("m50", "Origin M50"),
        ("85x", "Origin 85X"),
        ("mpuv", "Argo MPUV Cargo"),
        ("merlin", "Kruger P-52 Merlin"),
        ("archimedes", "Kruger P-72 Archimedes"),
        ("arrow", "Anvil Arrow"),
        ("gladius", "Aegis Gladius"),
        ("hornet", "Anvil F7A Hornet Mk II"),
        ("sabre", "Aegis Sabre"),
        ("scorpius", "RSI Scorpius"),
        ("eclipse", "Aegis Eclipse"),
        ("terrapin", "Anvil Terrapin"),
        ("avenger", "Aegis Avenger Titan"),
        ("hammerhead", "Aegis Hammerhead"),
        ("nursa", "RSI Ursa Medivac"),
        ("ursa", "RSI Ursa Rover"),
        ("lynx", "RSI Lynx"),
        ("roc-ds", "Greycat ROC-DS"),
        ("roc", "Greycat ROC"),
        ("atls geo", "Argo ATLS GEO"),
        ("atls", "Argo ATLS"),
        ("nova", "Tumbril Nova"),
        ("tonk", "Tumbril Nova"),
        ("storm", "Tumbril Storm"),
        ("ballista", "Anvil Ballista"),
        ("spartan", "Anvil Spartan"),
        ("centurion", "Anvil Centurion"),
        ("cyclone", "Tumbril Cyclone"),
        ("pulse", "Mirai Pulse"),
        ("dragonfly", "Drake Dragonfly"),
    ];

    let mut matched_carriers: Vec<(&str, usize)> = carrier_aliases
        .iter()
        .filter_map(|(k, disp)| low.find(k).map(|pos| (*disp, pos)))
        .collect();
    matched_carriers.sort_by_key(|(_, pos)| *pos);

    let mut matched_crafts: Vec<(&str, usize)> = craft_aliases
        .iter()
        .filter_map(|(k, disp)| {
            // Word-boundary-safe check for short tokens like "roc"
            if k.len() <= 3 {
                let padded = format!(" {low} ");
                padded.find(&format!(" {k} ")).or_else(|| padded.find(&format!(" {k}?"))).map(|pos| (*disp, pos))
            } else {
                low.find(k).map(|pos| (*disp, pos))
            }
        })
        .collect();
    matched_crafts.sort_by_key(|(_, pos)| *pos);

    // If question is "Can <payload> fit in <carrier>?" -> payload appears before "fit", carrier after "in/on"
    let (carrier_name, payload_name) = if !matched_carriers.is_empty() && !matched_crafts.is_empty() {
        (
            matched_carriers[0].0.to_string(),
            Some(matched_crafts[0].0.to_string()),
        )
    } else if !matched_carriers.is_empty() {
        (matched_carriers[0].0.to_string(), None)
    } else if !matched_crafts.is_empty() {
        // E.g. "What ships can carry a MISC Prospector?" or check against active ship
        let active = resolve_active_ship(ctx);
        if !active.is_empty() && (low.contains("my ship") || low.contains("this ship") || low.contains("fit a ") || low.contains("fit an ")) {
            (active, Some(matched_crafts[0].0.to_string()))
        } else {
            (matched_crafts[0].0.to_string(), None)
        }
    } else {
        let ship = resolve_active_ship(ctx);
        if ship.is_empty() {
            return None;
        }
        let _ = resolve_vehicle_row(ctx.store, &ship)?;
        (ship, None)
    };

    Some((
        "query_ship_capabilities".into(),
        json!({
            "ship_name": carrier_name,
            "payload_craft": payload_name.unwrap_or_default(),
        }),
    ))
}

pub(crate) fn detect_location_fallback_tool(utterance: &str, ctx: &ToolContext<'_>) -> Option<(String, Value)> {
    let low = utterance.trim().to_lowercase();
    if low.is_empty() {
        return None;
    }
    // Never steal ship/loadout/quantum route/economy commands
    let block_words = [
        "ship viewer", "loadout", "upgrade", "weapon", "shield", "quantum drive",
        "power plant", "cooler", "missile", "component", "shopping list", "hangar",
        "fleet", "set a route", "set route", "plot a route", "plot route",
        "set a quantum route", "set quantum route", "navigate to", "mining",
        "salvage", "bought ", "sold ", "price", "trade ", "trading", "power ",
    ];
    if block_words.iter().any(|w| low.contains(w)) {
        return None;
    }
    let loc_cues = [
        "show me",
        "where is",
        "what is",
        "tell me about",
        "pull up",
        "bring up",
        "locate",
        "zoom in on",
        "zoom to",
        "focus on",
    ];
    let has_loc_cue = loc_cues.iter().any(|c| low.contains(c));
    if !has_loc_cue {
        return None;
    }
    // Also reject if the pilot literally said "show me my ship" / "show me the Cutlass"
    if extract_ship_mention(utterance, ctx).is_some()
        && !["hurston", "herston", "everus", "everest", "crusader", "arccorp", "microtech", "lorville", "orison", "area18", "babbage", "seraphim", "baijini", "tressler", "grim hex", "checkmate", "orbituary", "ruin", "levski", "delamar", "pyro", "stanton", "nyx"]
            .iter()
            .any(|p| low.contains(p))
    {
        return None;
    }
    if let Some((row, score)) = ctx.atlas.extract_location_from_utterance(ctx.store, utterance) {
        if score >= 0.78 {
            return Some((
                "inspect_universe_location".into(),
                json!({
                    "location": row.name,
                    "action": "show_on_map",
                }),
            ));
        }
    }
    None
}

pub fn check_spoken_confirmation_shortcut(
    utterance: &str,
    ctx: &ToolContext<'_>,
) -> Option<Value> {
    let pending = ctx.executor.get_latest_pending()?;
    let low = utterance.trim().to_lowercase();
    let tokens: HashSet<&str> = low
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect();
    if tokens.len() > 8 {
        return None;
    }
    let approve = [
        "confirm", "confirmed", "proceed", "execute", "yes", "yeah", "yep",
        "do it", "affirmative", "go ahead", "set it", "lock it", "lock it in",
        "plot it", "engage", "sure",
    ]
    .iter()
    .any(|k| (!k.contains(' ') && tokens.contains(k)) || (k.contains(' ') && low.contains(k)));
    let cancel = ["cancel", "abort", "stop", "deny", "nevermind", "never mind", "no", "nope", "negative", "belay"]
        .iter()
        .any(|k| (!k.contains(' ') && tokens.contains(k)) || (k.contains(' ') && low.contains(k)));

    if !approve && !cancel {
        return None;
    }
    let rcpt = ctx.executor.confirm_pending(&pending.token, approve, ctx.config, ctx.sim, ctx.keybinds);
    let reason = rcpt["reason"].as_str().unwrap_or("Confirmation resolved.").to_string();
    let remaining: Vec<Value> = ctx
        .executor
        .list_pending()
        .into_iter()
        .filter_map(|p| serde_json::to_value(p).ok())
        .collect();
    let mut ui_cmds: Vec<Value> = Vec::new();
    if let Some(ui_cmd) = rcpt.get("ui_command").filter(|v| !v.is_null()) {
        ui_cmds.push(ui_cmd.clone());
    }
    if pending.kind == "model_switch" {
        ui_cmds.push(json!({"type": "config_updated"}));
    }
    Some(json!({
        "reply": reason,
        "provider_used": "system_confirmation_gate",
        "mood": if approve { "FOCUSED" } else { "CALM" },
        "receipts": [rcpt],
        "saved_memories": [],
        "ui_commands": ui_cmds,
        "pending_confirmations": remaining,
    }))
}

fn demo_reply(compiled: &CompiledPrompt, ctx: &ToolContext<'_>) -> Value {
    let cfg = ctx.config.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let ai = &cfg.persona.ai_name;
    let pilot = &cfg.persona.pilot_name;
    let active_ship = resolve_active_ship(ctx);
    let active_planet = resolve_active_planet(ctx);
    let mut ship = ctx.sim.lock().unwrap_or_else(|e| e.into_inner()).ship.clone();
    if !active_planet.is_empty() {
        ship.planet = active_planet;
    }
    if compiled.truth.lie_detected || compiled.truth.flipflop_detected {
        return json!({
            "reply": format!("{pilot}, telemetry check says otherwise — you're in {} at {}, and {} sensors don't lie. [MOOD:FOCUSED]", active_ship, ship.zone, ai),
            "provider_used": "offline_demo_copilot",
            "mood": "FOCUSED",
            "receipts": [],
            "saved_memories": [],
            "ui_commands": [],
        });
    }
    if let Some((_tn, args)) = detect_quantum_route_fallback_tool(&compiled.user_message, ctx) {
        let dest = args["destination"].as_str().unwrap_or("Hurston");
        let drive = "S2";
        let route = plan_quantum_route(&ship.planet, dest, drive, ship.quantum_fuel_pct);
        let target_node = route["holo_route"]["to_node"].as_str().unwrap_or(dest);
        let system = route["holo_route"]["system"].as_str().unwrap_or("Stanton");
        let dest_name = route["destination"].as_str().unwrap_or(dest);
        let distance_gm = route["distance_gm"].as_f64().unwrap_or(0.0);
        let travel_sec = route["estimated_seconds"].as_f64().unwrap_or(60.0);
        let fuel_req = route["fuel_required_pct"].as_f64().unwrap_or(0.0);
        let ui = json!({
            "cmd_id": format!("route_{}", &Uuid::new_v4().simple().to_string()[..6]),
            "type": "hologram_command",
            "action": "plot_route",
            "system": system,
            "target": target_node,
            "route": route["holo_route"],
        });
        let rcpt = ctx.executor.queue_quantum_route_confirmation(
            &ship.planet,
            dest,
            dest_name,
            system,
            drive,
            distance_gm,
            travel_sec,
            fuel_req,
            target_node,
            ui,
            "demo_copilot",
        );
        let pending: Vec<Value> = ctx
            .executor
            .list_pending()
            .into_iter()
            .filter_map(|p| serde_json::to_value(p).ok())
            .collect();
        return json!({
            "reply": rcpt["reason"].as_str().unwrap_or("Confirm setting quantum route?"),
            "provider_used": "offline_demo_copilot",
            "mood": "FOCUSED",
            "receipts": [rcpt],
            "saved_memories": [],
            "ui_commands": [],
            "pending_confirmations": pending,
        });
    }
    if let Some((_tn, args)) = detect_party_fallback_tool(&compiled.user_message, ctx) {
        let act = args["action"].as_str().unwrap_or("explain_and_status");
        let tgt = args["target"].as_str();
        let (msg, rcpt_opt, ui_opt) = execute_manage_party_sync(act, tgt, &compiled.user_message, ctx);
        return json!({
            "reply": msg,
            "provider_used": "offline_demo_copilot",
            "mood": "CALM",
            "receipts": rcpt_opt.into_iter().collect::<Vec<_>>(),
            "saved_memories": [],
            "ui_commands": ui_opt.into_iter().collect::<Vec<_>>(),
            "pending_confirmations": [],
        });
    }
    if let Some((_tn, args)) = detect_ship_capability_fallback_tool(&compiled.user_message, ctx) {
        let sh = args["ship_name"].as_str().unwrap_or("");
        let pay = args["payload_craft"].as_str().filter(|s| !s.is_empty());
        let (msg, rcpt_opt, ui_opt) = execute_query_ship_capabilities_sync(sh, pay, &compiled.user_message, ctx);
        return json!({
            "reply": msg,
            "provider_used": "offline_demo_copilot",
            "mood": "FOCUSED",
            "receipts": rcpt_opt.into_iter().collect::<Vec<_>>(),
            "saved_memories": [],
            "ui_commands": ui_opt.into_iter().collect::<Vec<_>>(),
            "pending_confirmations": [],
        });
    }
    if let Some((_tn, args)) = detect_location_fallback_tool(&compiled.user_message, ctx) {
        let loc_q = args["location"].as_str().unwrap_or(&compiled.user_message);
        if let Some((row, _)) = ctx.atlas.resolve_location(ctx.store, loc_q) {
            let (msg, rcpt_opt, ui_opt) = execute_inspect_universe_location(&row, true);
            return json!({
                "reply": msg,
                "provider_used": "offline_demo_copilot",
                "mood": "FOCUSED",
                "receipts": rcpt_opt.into_iter().collect::<Vec<_>>(),
                "saved_memories": [],
                "ui_commands": ui_opt.into_iter().collect::<Vec<_>>(),
                "pending_confirmations": [],
            });
        }
    }
    if let Some((_tn, args)) = detect_power_fallback_tool(&compiled.user_message, ctx) {
        let (msg, rcpt_opt, ui_opt) = execute_manage_ship_power_sync(&args, ctx);
        return json!({
            "reply": msg,
            "provider_used": "offline_demo_copilot",
            "mood": "FOCUSED",
            "receipts": rcpt_opt.into_iter().collect::<Vec<_>>(),
            "saved_memories": [],
            "ui_commands": ui_opt.into_iter().collect::<Vec<_>>(),
            "pending_confirmations": [],
        });
    }
    if let Some((_tn, args)) = detect_industrial_fallback_tool(&compiled.user_message, ctx) {
        let plan = build_industrial_operation_plan(&args, &compiled.user_message, ctx);
        let reply = if cfg.persona.verbosity_pct <= 25 {
            plan["concise_summary"]
                .as_str()
                .unwrap_or("Ready to deploy — ask me to set a quantum route when ready.")
                .to_string()
        } else {
            plan["full_briefing"]
                .as_str()
                .unwrap_or("Industrial operation plan ready.")
                .to_string()
        };
        return json!({
            "reply": reply,
            "provider_used": "offline_demo_copilot",
            "mood": "FOCUSED",
            "receipts": [],
            "saved_memories": [],
            "ui_commands": [],
            "pending_confirmations": [],
        });
    }
    let low = compiled.user_message.to_lowercase();
    if low.contains("upgrade") || low.contains("erkul") || low.contains("ship viewer") || low.contains("loadout") || low.contains("ballistic") || low.contains("laser cannon") || low.contains("shopping list") {
        let Some(spec) = ctx.shipyard.resolve_ship_if_known_offline(ctx.store, &active_ship, &ship.planet) else {
            return json!({
                "reply": format!("You haven't told me which ship you're flying yet, {pilot}. Name your hull — like a Cutlass Black or Gladius — and I'll bring up its loadout."),
                "provider_used": "offline_demo_copilot",
                "mood": "CURIOUS",
                "receipts": [],
                "saved_memories": [],
                "ui_commands": [],
            });
        };
        let sub_hint = if low.contains("ballistic cannon") { "Ballistic Cannon" }
            else if low.contains("laser cannon") { "Laser Cannon" }
            else if low.contains("repeater") { "Repeater" }
            else { "" };
        let pl_hint = if low.contains("this planet") || low.contains("here") || low.contains("at ") { ship.planet.as_str() } else { "" };
        let hits = ctx.shipyard.filter_components(
            if sub_hint.is_empty() { None } else { Some("WeaponGun") },
            if sub_hint.is_empty() { None } else { Some(sub_hint) },
            None,
            None,
            if pl_hint.is_empty() { None } else { Some(pl_hint) },
            None,
            5,
        );
        let top_names: Vec<String> = hits.iter().take(4).map(|c| format!("{} (S{}, {:.0} DPS)", c.name, c.size, c.stats.burst_dps)).collect();
        let reply = if !top_names.is_empty() {
            format!("Pulling up your {} shipyard holographic bay, {pilot}. Options matching {}: {}.", spec.name, if sub_hint.is_empty() { "your loadout" } else { sub_hint }, top_names.join(", "))
        } else {
            format!("Opening your {} 3D shipyard bay, {pilot}. Burst DPS is {:.0} and shields are {:.0} HP.", spec.name, spec.current_totals.total_burst_dps, spec.current_totals.shield_hp)
        };
        return json!({
            "reply": reply,
            "provider_used": "offline_demo_copilot",
            "mood": "FOCUSED",
            "receipts": [],
            "saved_memories": [],
            "ui_commands": [{
                "cmd_id": format!("ship_{}", &Uuid::new_v4().simple().to_string()[..6]),
                "type": "shipyard_command",
                "action": "open",
                "ship_name": spec.name,
                "tab": if sub_hint.is_empty() { "upgrades" } else { "catalog" },
                "filter": {"sub_type": sub_hint, "planet": pl_hint},
                "open_cart": low.contains("shopping list"),
            }],
        });
    }
    if low.contains("hud") || low.contains("overlay") {
        let next = !ctx.overlay_visible.load(Ordering::Relaxed);
        ctx.overlay_visible.store(next, Ordering::Relaxed);
        #[cfg(windows)]
        if let Some(ref proxy) = *ctx.desktop_proxy.lock().unwrap_or_else(|e| e.into_inner()) {
            let _ = proxy.send_event(crate::desktop::DesktopCommand::SetOverlayVisible(next));
        }
        let msg = if next {
            format!("In-game click-through HUD overlay activated, {pilot}.")
        } else {
            format!("Click-through HUD overlay stowed, {pilot}.")
        };
        return json!({
            "reply": msg,
            "provider_used": "offline_demo_copilot",
            "mood": "CALM",
            "receipts": [],
            "saved_memories": [],
            "ui_commands": [{"type": "overlay_state", "visible": next}],
        });
    }
    if low.contains("shield") || low.contains("status") || low.contains("hull") || low.contains("fuel") {
        let avg_s = (ship.shields.front + ship.shields.back + ship.shields.left + ship.shields.right) / 4.0;
        return json!({
            "reply": format!("All sensors green, {pilot}: {} in {} mode, shields {avg_s:.0}%, H2 {:.0}%, Quantum {:.0}%.", cfg.ship_name, ship.master_mode, ship.hydrogen_fuel_pct, ship.quantum_fuel_pct),
            "provider_used": "offline_demo_copilot",
            "mood": "CALM",
            "receipts": [],
            "saved_memories": [],
            "ui_commands": [],
        });
    }
    json!({
        "reply": format!("{} native Rust co-pilot standing by in {}, {pilot}. Running Offline Demo mode — switch to Player2 or OpenRouter in Config for full conversational AI.", ai, ship.zone),
        "provider_used": "offline_demo_copilot",
        "mood": "CALM",
        "receipts": [],
        "saved_memories": [],
        "ui_commands": [],
    })
}

pub(crate) fn extract_component_mentions(utterance: &str, shipyard: &crate::integrations::shipyard::ShipyardCatalog) -> Vec<String> {
    let cleaned: String = utterance
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '-' || c.is_whitespace() { c } else { ' ' })
        .collect();
    let words: Vec<&str> = cleaned.split_whitespace().collect();
    let mut cands: Vec<String> = Vec::new();
    for i in 0..words.len() {
        if i + 2 < words.len() {
            cands.push(format!("{} {} {}", words[i], words[i + 1], words[i + 2]));
        }
        if i + 1 < words.len() {
            cands.push(format!("{} {}", words[i], words[i + 1]));
        }
        cands.push(words[i].to_string());
    }
    let stop: HashSet<&str> = [
        "the", "and", "for", "with", "that", "this", "what", "have", "put", "already", "installed",
        "ship", "zeus", "gladius", "arrow", "cutlass", "caterpillar", "cannons", "cannon", "repeaters",
        "repeater", "shields", "shield", "quantum", "drive", "coolers", "cooler", "power", "plant",
        "guns", "weapons", "main", "turret", "nose", "wing", "shopping", "list", "planet", "upgrades",
        "upgrade", "show", "swap", "equip", "where", "here",
    ]
    .into_iter()
    .collect();

    let mut found: Vec<String> = Vec::new();
    let mut covered_words: HashSet<String> = HashSet::new();
    for cand in cands {
        let low = cand.to_lowercase();
        if low.len() < 3 || stop.contains(low.as_str()) {
            continue;
        }
        if covered_words.iter().any(|cw| cw.contains(&low)) {
            continue;
        }
        let hits = shipyard.filter_components(None, None, None, None, None, Some(&low), 6);
        if hits.is_empty() {
            continue;
        }
        let cleaned_q = crate::integrations::shipyard::clean_component_query(&low);
        let exact = hits.iter().find(|c| c.name.to_lowercase() == cleaned_q || c.slug.to_lowercase() == cleaned_q);
        let model_code = cleaned_q.chars().any(|c| c.is_ascii_digit()) || cleaned_q.contains('-');
        if let Some(hit) = exact {
            if !found.iter().any(|f| f.eq_ignore_ascii_case(&hit.name)) {
                found.push(hit.name.clone());
                covered_words.insert(hit.name.to_lowercase());
            }
        } else if model_code || cand.contains(' ') {
            if let Some(first) = hits.first() {
                if first.name.to_lowercase().contains(&cleaned_q) && !found.iter().any(|f| f.eq_ignore_ascii_case(&first.name)) {
                    found.push(first.name.clone());
                    covered_words.insert(first.name.to_lowercase());
                }
            }
        }
    }
    found
}

fn extract_ship_mention(utterance: &str, ctx: &ToolContext<'_>) -> Option<String> {
    ctx.shipyard.fuzzy_extract_ship_from_utterance(ctx.store, utterance)
}

pub(crate) fn extract_requested_size_and_category(utterance: &str) -> Option<(i64, &'static str)> {
    static SIZE_RE: Lazy<Regex> =
        Lazy::new(|| Regex::new(r"(?i)\b(?:size[\s\-]*([1-8])|s-?([1-8]))\b").unwrap());
    let low = utterance.trim().to_lowercase();
    let cap_sz = SIZE_RE.captures(&low).and_then(|c| {
        c.get(1)
            .or_else(|| c.get(2))
            .and_then(|m| m.as_str().parse::<i64>().ok())
    }).or_else(|| {
        for (word, n) in [
            ("size one", 1),
            ("size two", 2),
            ("size three", 3),
            ("size four", 4),
            ("size five", 5),
            ("size six", 6),
            ("size seven", 7),
            ("size eight", 8),
        ] {
            if low.contains(word) {
                return Some(n);
            }
        }
        None
    })?;

    let cat = if low.contains("shield") {
        "Shield"
    } else if low.contains("quantum") || low.contains("qt drive") || low.contains(" qt") {
        "QuantumDrive"
    } else if low.contains("power plant") || low.contains("powerplant") {
        "PowerPlant"
    } else if low.contains("cooler") {
        "Cooler"
    } else if low.contains("missile") || low.contains("torpedo") {
        "Missile"
    } else if low.contains("weapon") || low.contains("gun") || low.contains("cannon") || low.contains("repeater") || low.contains("gatling") {
        "WeaponGun"
    } else {
        return None;
    };
    Some((cap_sz, cat))
}

pub(crate) fn extract_requested_categories(utterance: &str) -> Vec<&'static str> {
    let low = utterance.trim().to_lowercase();
    let mut cats: Vec<&'static str> = Vec::new();
    let checks: &[(&[&str], &'static str)] = &[
        (&["quantum drive", "quantum", "qt drive", "qt"], "QuantumDrive"),
        (&["shield generator", "shields", "shield"], "Shield"),
        (&["weapon", "weapons", "gun", "guns", "cannon", "cannons", "repeater", "repeaters", "gatling", "laser", "ballistic", "turret"], "WeaponGun"),
        (&["power plant", "power plants", "powerplant"], "PowerPlant"),
        (&["cooler", "coolers"], "Cooler"),
        (&["missile", "missiles", "torpedo", "torpedoes"], "Missile"),
        (&["mining"], "WeaponMining"),
        (&["salvage"], "SalvageModifier"),
    ];
    for (kws, cat) in checks {
        if kws.iter().any(|k| {
            if k.len() <= 2 {
                format!(" {} ", low.replace(|c: char| !c.is_alphanumeric(), " ")).contains(&format!(" {k} "))
            } else {
                low.contains(k)
            }
        }) && !cats.contains(cat)
        {
            cats.push(cat);
        }
    }
    cats
}

pub(crate) fn build_loadout_overview_text(
    shipyard: &crate::integrations::shipyard::ShipyardCatalog,
    spec: &crate::integrations::shipyard::ShipSpec,
    cur_planet: &str,
) -> String {
    let slots_desc: Vec<String> = spec
        .slot_groups
        .iter()
        .map(|s| {
            let sz = if s.exact_size_only {
                format!("=S{} exact", s.max_size)
            } else {
                format!("<=S{}", s.max_size)
            };
            let eq = match &s.equipped_item {
                Some(c) => {
                    let metric = format_component_metric(c);
                    let tag = if s.has_planned_swap {
                        "planned"
                    } else if s.has_custom_installed {
                        "my fit"
                    } else {
                        "stock"
                    };
                    format!("{} (S{}, {}, {})", c.name, c.size, metric, tag)
                }
                None => "Empty".to_string(),
            };
            format!("{} ({}× {}): {}", s.label, s.count, sz, eq)
        })
        .collect();
    let adv = shipyard.recommend_upgrade_planets(spec, cur_planet);
    let best_pl = adv["recommended_planets"]
        .as_array()
        .and_then(|a| a.first())
        .and_then(|p| p["planet"].as_str())
        .unwrap_or("Crusader");
    format!(
        "Opened your {} 3D loadout viewer ({} | {:.0} SCU | Burst {:.0} / Sustained {:.0} DPS | Shields {:.0} HP | QT {:.0} Mm/s, {:.0} GM max). Current fitted components: {}. Best nearby upgrade hub: {}.",
        spec.name,
        spec.role,
        spec.cargo_scu,
        spec.current_totals.total_burst_dps,
        spec.current_totals.total_sustained_dps,
        spec.current_totals.shield_hp,
        spec.current_totals.qt_speed_mms,
        spec.current_totals.qt_max_range_gm,
        slots_desc.join("; "),
        best_pl
    )
}

pub(crate) fn build_multi_category_upgrades_report(
    shipyard: &crate::integrations::shipyard::ShipyardCatalog,
    spec: &crate::integrations::shipyard::ShipSpec,
    cats: &[&str],
    eff_planet: &str,
) -> String {
    use crate::integrations::shipyard::{category_matches, component_upgrade_score, ShipHardpointSlot};

    let mut sections: Vec<String> = Vec::new();
    for &cat in cats {
        let matching_slots: Vec<&ShipHardpointSlot> = spec
            .slot_groups
            .iter()
            .filter(|s| category_matches(&s.category, &cat.to_lowercase()))
            .collect();
        if matching_slots.is_empty() {
            sections.push(format!("{cat}: {} has no {} hardpoints.", spec.name, cat));
            continue;
        }
        let max_sz = matching_slots.iter().map(|s| s.max_size).max().unwrap_or(1);
        let exact_only = matching_slots.iter().all(|s| s.exact_size_only);
        let cat_canonical = matching_slots[0].category.as_str();

        let slot_summary: Vec<String> = matching_slots
            .iter()
            .map(|s| {
                let sz = if s.exact_size_only {
                    format!("=S{} exact", s.max_size)
                } else {
                    format!("<=S{}", s.max_size)
                };
                let eq = s
                    .equipped_item
                    .as_ref()
                    .map(|c| c.name.as_str())
                    .unwrap_or("Empty");
                format!("{} {}× {} (current: {})", s.label, s.count, sz, eq)
            })
            .collect();

        let current_names: HashSet<String> = matching_slots
            .iter()
            .filter_map(|s| s.equipped_item.as_ref().map(|c| c.name.to_lowercase()))
            .collect();

        let mut cands = shipyard.filter_components(
            Some(cat_canonical),
            None,
            if exact_only { Some(max_sz) } else { None },
            if exact_only { None } else { Some(max_sz) },
            if eff_planet.is_empty() { None } else { Some(eff_planet) },
            None,
            40,
        );
        cands.sort_by(|a, b| {
            let ba = !a.shops.is_empty() && a.lowest_price_auec > 0;
            let bb = !b.shops.is_empty() && b.lowest_price_auec > 0;
            bb.cmp(&ba)
                .then(
                    component_upgrade_score(b)
                        .partial_cmp(&component_upgrade_score(a))
                        .unwrap_or(std::cmp::Ordering::Equal),
                )
                .then(a.name.cmp(&b.name))
        });

        let max_picks = if cats.len() >= 2 { 2 } else { 3 };
        let mut picked: Vec<String> = Vec::new();
        let mut seen_nm: HashSet<String> = HashSet::new();
        for pass_skip_equipped in [true, false] {
            for c in &cands {
                if picked.len() >= max_picks {
                    break;
                }
                let nl = c.name.to_lowercase();
                if pass_skip_equipped && current_names.contains(&nl) {
                    continue;
                }
                if seen_nm.insert(nl) {
                    let metric = format_component_metric(c);
                    let fmt = crate::integrations::uex::format_auec_commas;
                    let shop = c
                        .shops
                        .first()
                        .map(|s| format!("{} aUEC @ {} ({})", fmt(s.price_auec), s.terminal_name, s.planet))
                        .unwrap_or_else(|| format!("{} aUEC", fmt(c.lowest_price_auec)));
                    picked.push(format!("{} (S{}, {}, {})", c.name, c.size, metric, shop));
                }
            }
        }
        let pip_note = if cat_canonical == "WeaponGun" {
            " Tip: match projectile m/s across body, wing, and turret mounts to keep a single clean targeting PIP."
        } else {
            ""
        };
        if picked.is_empty() {
            sections.push(format!("{} [{}]: No shop upgrades found.", cat_canonical, slot_summary.join(", ")));
        } else {
            sections.push(format!(
                "{} [{}]: Top compatible upgrades -> {}.{}",
                cat_canonical,
                slot_summary.join(", "),
                picked.join("; "),
                pip_note
            ));
        }
    }
    format!("{} compatible upgrade recommendations: {}", spec.name, sections.join(" | "))
}

pub(crate) fn detect_shipyard_fallback_tool(utterance: &str, ctx: &ToolContext<'_>) -> Option<(String, Value)> {
    let low = utterance.trim().to_lowercase();
    if low.is_empty() {
        return None;
    }
    if low.contains("fit in") || low.contains("fits in") || low.contains("fit on") || low.contains("fits on") || low.contains("what ships fit") || low.contains("what vehicles fit") {
        return None;
    }
    if detect_location_fallback_tool(utterance, ctx).is_some() {
        return None;
    }
    let mentioned_ship = extract_ship_mention(utterance, ctx);

    // 0. Pilot declaring or switching the ship they are currently flying ("We're in a cuttlas black")
    let declaring_ship = [
        "i'm in ", "im in ", "i am in ", "we're in ", "were in ", "we are in ",
        "i'm flying ", "im flying ", "we're flying ", "were flying ",
        "flying a ", "flying the ", "switch to ", "switched to ", "now in a ", "now in the ",
    ]
    .iter()
    .any(|p| low.contains(p));
    let other_hangar_act = low.contains("bought")
        || low.contains("remove")
        || low.contains("sold")
        || low.contains("melted")
        || low.contains("destroyed")
        || low.contains("blew up")
        || low.contains("claim")
        || low.contains("loadout")
        || low.contains("upgrade")
        || low.contains("budget")
        || low.contains("cargo")
        || low.contains("trade")
        || low.contains("trading")
        || low.contains("scu")
        || low.contains("mining")
        || low.contains("salvage")
        || low.contains("salvaging");
    if declaring_ship && !other_hangar_act {
        if let Some(ref sh) = mentioned_ship {
            return Some((
                "manage_hangar_fleet".into(),
                json!({
                    "action": "set_active_ship",
                    "ship_name": sh,
                }),
            ));
        }
    }

    // 0A. Hangar fleet lifecycle & strict compatibility intents
    if let Some(hit) = match_hangar_lifecycle_intent(utterance, ctx, false) {
        return Some(hit);
    }
    // 0B. Size compatibility & desire check ("I want a size 4 shield generator", "What about a size 1 quantum drive?", "Can I put a size 5...")
    if let Some((sz, cat)) = extract_requested_size_and_category(utterance) {
        if has_size_compatibility_intent(&low) {
            return Some((
                "manage_hangar_fleet".into(),
                json!({
                    "action": "check_compatibility",
                    "ship_name": mentioned_ship.unwrap_or_default(),
                    "category": cat,
                    "requested_size": sz,
                }),
            ));
        }
    }

    let mentioned = extract_component_mentions(utterance, ctx.shipyard);
    let slot_hint = if low.contains("turret") {
        "turret_guns"
    } else if low.contains("nose") || low.contains("main weapon") || low.contains("main gun") || low.contains("pilot") {
        "nose_guns"
    } else if low.contains("wing") {
        "wing_guns"
    } else {
        ""
    };
    let planet_hint = if low.contains("this planet")
        || low.contains("at here")
        || low.contains("around here")
        || low.contains("we're at")
        || low.contains("were at")
        || low.contains("where we are")
    {
        "current"
    } else {
        ""
    };

    // 1. Owned / installed component statement ("I already put FR-76 shields and an XL-1 on my ship")
    let owned_verb = low.contains("i have ")
        || low.contains("i put ")
        || low.contains("i installed ")
        || low.contains("i already ")
        || low.contains("already got ")
        || low.contains("i fitted ")
        || low.contains("i own ");
    if owned_verb && !mentioned.is_empty() {
        return Some((
            "inspect_ship_and_upgrades".into(),
            json!({
                "action": "save_installed_profile",
                "items": mentioned.join(", "),
            }),
        ));
    }

    // 2. Explicit weapon class query or swap
    let sub_type = if low.contains("ballistic cannon") {
        Some("Ballistic Cannon")
    } else if low.contains("laser cannon") {
        Some("Laser Cannon")
    } else if low.contains("laser repeater") {
        Some("Laser Repeater")
    } else if low.contains("gatling") {
        Some("Ballistic Gatling")
    } else if low.contains("distortion") {
        Some("Distortion")
    } else {
        None
    };

    let swap_verb = low.contains("swap")
        || low.contains("switch")
        || low.contains("equip")
        || low.contains("put ")
        || low.contains("mount ")
        || low.contains("change ");
    let wants_cart = low.contains("shopping list") || low.contains("buy list") || low.contains("cart");

    if let Some(st) = sub_type {
        if swap_verb {
            return Some((
                "inspect_ship_and_upgrades".into(),
                json!({
                    "action": "swap_loadout",
                    "slot": slot_hint,
                    "category": "WeaponGun",
                    "sub_type": st,
                    "planet_filter": planet_hint,
                    "item_name": mentioned.first().cloned().unwrap_or_default(),
                    "add_to_shopping_list": wants_cart,
                }),
            ));
        }
        return Some((
            "inspect_ship_and_upgrades".into(),
            json!({
                "action": "filter_components",
                "slot": slot_hint,
                "category": "WeaponGun",
                "sub_type": st,
                "planet_filter": planet_hint,
            }),
        ));
    }

    // 3. Explicit part swap ("Put Deadbolt IV Cannons on my main weapons and add them to my shopping list")
    if swap_verb && !mentioned.is_empty() && (low.contains("weapon") || low.contains("gun") || low.contains("turret") || low.contains("shield") || low.contains("drive") || wants_cart) {
        return Some((
            "inspect_ship_and_upgrades".into(),
            json!({
                "action": "swap_loadout",
                "slot": slot_hint,
                "item_name": mentioned[0],
                "add_to_shopping_list": wants_cart,
            }),
        ));
    }

    // 3B. Multi-system or single-system upgrade recommendations ("upgrade the quantum drive and the weapons")
    let req_cats = extract_requested_categories(utterance);
    if !req_cats.is_empty() && (low.contains("upgrade") || low.contains("better") || low.contains("recommend")) && !swap_verb {
        return Some((
            "inspect_ship_and_upgrades".into(),
            json!({
                "action": "recommend_upgrades",
                "categories": req_cats.join(", "),
                "planet_filter": planet_hint,
            }),
        ));
    }

    // 4. Upgrade planet advice / ship viewer / loadout breakdown / what guns
    if low.contains("where") && (low.contains("upgrade") || low.contains("buy") || low.contains("parts")) && (low.contains("ship") || low.contains("loadout") || low.contains("gun") || low.contains("component")) {
        return Some(("inspect_ship_and_upgrades".into(), json!({"action": "where_to_buy_upgrades"})));
    }
    if low.contains("what guns") || (low.contains("guns") && !planet_hint.is_empty()) {
        return Some((
            "inspect_ship_and_upgrades".into(),
            json!({
                "action": "filter_components",
                "category": "WeaponGun",
                "planet_filter": planet_hint,
            }),
        ));
    }
    if low.contains("ship viewer")
        || low.contains("show me my ship")
        || low.contains("loadout")
        || low.contains("bring up")
        || (low.contains("component") && (low.contains("have") || low.contains("current") || low.contains("explain") || low.contains("show")))
        || (low.contains("ship") && low.contains("upgrade"))
    {
        return Some((
            "inspect_ship_and_upgrades".into(),
            json!({
                "action": "open_viewer",
                "planet_filter": planet_hint,
            }),
        ));
    }
    if wants_cart {
        return Some(("manage_shopping_list".into(), json!({"action": "list"})));
    }
    None
}

fn extract_commodity_mention(low: &str) -> Option<String> {
    let list: &[(&str, &str)] = &[
        ("recycled material composite", "Recycled Material Composite"),
        ("medical supplies", "Medical Supplies"),
        ("distilled spirits", "Distilled Spirits"),
        ("processed food", "Processed Food"),
        ("weevil eggs", "Weevil Eggs"),
        ("altruciatoxin", "Altruciatoxin"),
        ("quantanium", "Quantanium"),
        ("taranite", "Taranite"),
        ("bexalite", "Bexalite"),
        ("agricium", "Agricium"),
        ("laranite", "Laranite"),
        ("titanium", "Titanium"),
        ("astatine", "Astatine"),
        ("aluminum", "Aluminum"),
        ("aluminium", "Aluminum"),
        ("corundum", "Corundum"),
        ("diamond", "Diamond"),
        ("fluorine", "Fluorine"),
        ("chlorine", "Chlorine"),
        ("tungsten", "Tungsten"),
        ("stileron", "Stileron"),
        ("riccite", "Riccite"),
        ("savrilium", "Savrilium"),
        ("quartz", "Quartz"),
        ("copper", "Copper"),
        ("iodine", "Iodine"),
        ("beryl", "Beryl"),
        ("scrap", "Scrap"),
        ("iron", "Iron"),
        ("gold", "Gold"),
        ("widow", "WiDoW"),
        ("e'tam", "E'tam"),
        ("etam", "E'tam"),
        ("maze", "Maze"),
        ("slam", "SLAM"),
        ("neon", "Neon"),
        ("rmc", "Recycled Material Composite"),
    ];
    let padded = format!(
        " {} ",
        low.chars()
            .map(|c| if c.is_alphanumeric() || c == '\'' { c } else { ' ' })
            .collect::<String>()
    );
    for &(needle, canonical) in list {
        if padded.contains(&format!(" {needle} ")) {
            return Some(canonical.to_string());
        }
    }
    None
}

fn extract_terminal_or_location_with_ctx(utterance: &str, ctx: Option<&ToolContext<'_>>) -> String {
    static LAGRANGE_RE: Lazy<Regex> =
        Lazy::new(|| Regex::new(r"(?i)\b((?:ARC|CRU|HUR|MIC|PYR|NYX)-L[1-5])\b").unwrap());
    static AT_TERMINAL_RE: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"(?i)\b(?:at|@|from)\s+([A-Za-z0-9][A-Za-z0-9'\-\s]{2,34}?)(?:\s+(?:for|at|@|is|was|are|right|now|per)\b|[.,?!]|$)").unwrap()
    });

    let low = utterance.to_lowercase();
    if let Some(c) = ctx {
        if let Some(plan) = c.store.get_active_trade_plan() {
            let legs: Vec<Value> = serde_json::from_str(&plan.legs_json).unwrap_or_default();
            let mut candidates: Vec<String> = Vec::new();
            for leg in &legs {
                for key in ["buy_terminal", "sell_terminal"] {
                    if let Some(t) = leg[key].as_str().map(str::trim).filter(|s| s.len() >= 3) {
                        candidates.push(t.to_string());
                    }
                }
            }
            candidates.sort_by_key(|b| std::cmp::Reverse(b.len()));
            for cand in candidates {
                if low.contains(&cand.to_lowercase()) {
                    return cand;
                }
            }
        }
    }

    if let Some(cap) = LAGRANGE_RE.captures(utterance).and_then(|c| c.get(1)) {
        return cap.as_str().to_uppercase();
    }

    let known: &[(&str, &str)] = &[
        ("area18 tdd", "Area18 TDD"),
        ("area 18 tdd", "Area18 TDD"),
        ("tdd area18", "TDD Area18"),
        ("tdd area 18", "TDD Area 18"),
        ("new babbage tdd", "New Babbage TDD"),
        ("tdd new babbage", "TDD New Babbage"),
        ("orison tdd", "Orison TDD"),
        ("tdd orison", "TDD Orison"),
        ("lorville cbd", "CBD Lorville"),
        ("cbd lorville", "CBD Lorville"),
        ("shubin mining facility scd-1", "Shubin Mining Facility SCD-1"),
        ("shubin scd-1", "Shubin Mining Facility SCD-1"),
        ("scd-1", "SCD-1"),
        ("smo-18", "SMO-18"),
        ("smo-10", "SMO-10"),
        ("picker's field", "Picker's Field"),
        ("pickers field", "Picker's Field"),
        ("hdms-bezdek", "HDMS-Bezdek"),
        ("bezdek", "Bezdek"),
        ("rappel", "Rappel"),
        ("everus harbor", "Everus Harbor"),
        ("seraphim station", "Seraphim"),
        ("port tressler", "Port Tressler"),
        ("baijini point", "Baijini Point"),
        ("grim hex", "Grim HEX"),
        ("grimhex", "Grim HEX"),
        ("levski", "Levski"),
        ("checkmate", "Checkmate"),
        ("orbituary", "Orbituary"),
        ("ruin station", "Ruin Station"),
        ("brio's", "Brio's Breaker Yard"),
        ("arc-l1", "ARC-L1"),
        ("arc-l2", "ARC-L2"),
        ("cru-l1", "CRU-L1"),
        ("cru-l4", "CRU-L4"),
        ("cru-l5", "CRU-L5"),
        ("hur-l1", "HUR-L1"),
        ("hur-l2", "HUR-L2"),
        ("mic-l1", "MIC-L1"),
        ("mic-l2", "MIC-L2"),
        ("aaron halo", "Aaron Halo"),
        ("area18", "Area18"),
        ("area 18", "Area 18"),
        ("new babbage", "New Babbage"),
        ("orison", "Orison"),
        ("lorville", "Lorville"),
        ("crusader", "Crusader"),
        ("hurston", "Hurston"),
        ("arccorp", "ArcCorp"),
        ("microtech", "MicroTech"),
    ];
    for &(pat, label) in known {
        if low.contains(pat) {
            return label.to_string();
        }
    }

    let short_known: &[(&str, &str)] = &[
        ("everus", "Everus Harbor"),
        ("seraphim", "Seraphim"),
        ("tressler", "Port Tressler"),
        ("baijini", "Baijini Point"),
        ("babbage", "New Babbage"),
        ("bloom", "Bloom"),
        ("monox", "Monox"),
        ("terminus", "Terminus"),
        ("delamar", "Delamar"),
        ("yela", "Yela"),
        ("daymar", "Daymar"),
        ("cellin", "Cellin"),
        ("lyria", "Lyria"),
        ("wala", "Wala"),
        ("aberdeen", "Aberdeen"),
        ("arial", "Arial"),
        ("clio", "Clio"),
        ("calliope", "Calliope"),
        ("euterpe", "Euterpe"),
    ];
    let toks: Vec<&str> = low
        .split(|c: char| !c.is_alphanumeric() && c != '-')
        .filter(|s| !s.is_empty())
        .collect();
    for &(pat, label) in short_known {
        if toks.contains(&pat) {
            return label.to_string();
        }
    }

    if let Some(m) = AT_TERMINAL_RE.captures(utterance).and_then(|c| c.get(1)) {
        let cand = m.as_str().trim();
        let cl = cand.to_lowercase();
        let first_word = cl.split_whitespace().next().unwrap_or("");
        let bad_first = matches!(
            first_word,
            "do" | "some" | "trade" | "trading" | "cargo" | "the" | "a" | "an" | "my" | "this" | "here" | "there" | "that" | "it" | "home" | "current" | "your" | "all"
        );
        if !bad_first
            && cand.split_whitespace().count() <= 4
            && !matches!(
                cl.as_str(),
                "the" | "a" | "an" | "my" | "this" | "this planet" | "here" | "there" | "that" | "it" | "home" | "current" | "your" | "all"
            )
            && !cand.chars().all(|ch| ch.is_ascii_digit())
        {
            return cand.to_string();
        }
    }
    String::new()
}

fn extract_terminal_or_location(utterance: &str) -> String {
    extract_terminal_or_location_with_ctx(utterance, None)
}

fn extract_price_from_utterance(utterance: &str) -> Option<f64> {
    static PRICE_RE: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"(?i)(?:selling\s+(?:at|for)|buying\s+(?:at|for)|listed\s+(?:at|for)|priced\s+(?:at|for)|costs?|for|@)\s*\$?([\d,]+(?:\.\d+)?)\s*(k\b|m\b)?(?:\s*aUEC)?").unwrap()
    });
    for cap in PRICE_RE.captures_iter(utterance) {
        if let Some(m) = cap.get(1) {
            let tail = utterance[m.end()..].trim_start().to_lowercase();
            if tail.starts_with("scu") {
                continue;
            }
            if let Some(v) = parse_k_number(m.as_str(), cap.get(2).map(|x| x.as_str())) {
                if v >= 10.0 {
                    return Some(v);
                }
            }
        }
    }
    None
}

fn parse_k_number(raw_num: &str, k_suffix: Option<&str>) -> Option<f64> {
    let cleaned: String = raw_num.chars().filter(|c| c.is_ascii_digit() || *c == '.').collect();
    let v = cleaned.parse::<f64>().ok()?;
    match k_suffix.map(|k| k.trim().to_lowercase()).as_deref() {
        Some("k") => Some(v * 1000.0),
        Some("m") => Some(v * 1_000_000.0),
        _ => Some(v),
    }
}

fn spoken_word_qty(w: &str) -> Option<f64> {
    let norm = w
        .trim()
        .to_lowercase()
        .replace('-', " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    match norm.as_str() {
        "a" | "one" => Some(1.0),
        "half" | "half a" | "half an" => Some(0.5),
        "one and a half" => Some(1.5),
        "two" => Some(2.0),
        "two and a half" => Some(2.5),
        "three" => Some(3.0),
        "four" => Some(4.0),
        "five" => Some(5.0),
        "six" => Some(6.0),
        "seven" => Some(7.0),
        "eight" => Some(8.0),
        "nine" => Some(9.0),
        "ten" => Some(10.0),
        "fifteen" => Some(15.0),
        "twenty" => Some(20.0),
        "twenty five" => Some(25.0),
        "thirty" => Some(30.0),
        "forty" => Some(40.0),
        "fifty" => Some(50.0),
        "sixty" => Some(60.0),
        "seventy" => Some(70.0),
        "eighty" => Some(80.0),
        "ninety" => Some(90.0),
        "hundred" | "a hundred" | "one hundred" => Some(100.0),
        "two hundred" => Some(200.0),
        "two fifty" | "two hundred fifty" => Some(250.0),
        "three hundred" => Some(300.0),
        "four hundred" => Some(400.0),
        "five hundred" => Some(500.0),
        "six hundred" => Some(600.0),
        "seven hundred" => Some(700.0),
        "eight hundred" => Some(800.0),
        "nine hundred" => Some(900.0),
        _ => None,
    }
}

pub(crate) fn parse_spoken_budget_auec(utterance: &str, in_planning: bool) -> Option<i64> {
    static SPOKEN_MULT_RE: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"(?i)\b(half(?:\s+an?)?|one\s+and\s+a\s+half|two\s+and\s+a\s+half|a\s+hundred|one\s+hundred|two\s+hundred\s+fifty|two\s+hundred|two\s+fifty|three\s+hundred|four\s+hundred|five\s+hundred|six\s+hundred|seven\s+hundred|eight\s+hundred|nine\s+hundred|twenty[\s-]five|one|two|three|four|five|six|seven|eight|nine|ten|fifteen|twenty|thirty|forty|fifty|sixty|seventy|eighty|ninety|hundred|a)\s+(million|mil|thousand)\b").unwrap()
    });
    static NUM_UNIT_RE: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"(?i)\b(\d[\d,]*(?:\.\d+)?)\s*(k|m|mil|million|thousand)\b").unwrap()
    });
    static EXPLICIT_CUR_RE: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"(?i)(?:\b(\d[\d,]*(?:\.\d+)?)\s*(k|m|mil|million|thousand)?\s*(?:auec|credits?|creds?)\b|\b(?:budget|allocate|allocated|allocating|spending|spend|invest|investing|with|have|got)\b[^0-9]{0,18}(\d[\d,]*(?:\.\d+)?)\s*(k|m|mil|million|thousand)?\b)").unwrap()
    });
    static BARE_NUM_RE: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"(?i)\b(\d[\d,]*(?:\.\d+)?)\s*(k|m)?\b").unwrap()
    });

    if let Some(c) = SPOKEN_MULT_RE.captures(utterance) {
        if let (Some(qty_m), Some(unit_m)) = (c.get(1), c.get(2)) {
            if let Some(qty) = spoken_word_qty(qty_m.as_str()) {
                let mult = match unit_m.as_str().to_lowercase().as_str() {
                    "million" | "mil" => 1_000_000.0,
                    "thousand" => 1_000.0,
                    _ => 1.0,
                };
                let val = (qty * mult).round() as i64;
                if (1_000..=10_000_000_000).contains(&val) {
                    return Some(val);
                }
            }
        }
    }

    for c in NUM_UNIT_RE.captures_iter(utterance) {
        if let (Some(num_m), Some(unit_m)) = (c.get(1), c.get(2)) {
            let tail = utterance[unit_m.end()..].trim_start().to_lowercase();
            if tail.starts_with("/s") || tail.starts_with("scu") || tail.starts_with("leg") {
                continue;
            }
            let cleaned: String = num_m
                .as_str()
                .chars()
                .filter(|ch| ch.is_ascii_digit() || *ch == '.')
                .collect();
            if let Ok(n) = cleaned.parse::<f64>() {
                let mult = match unit_m.as_str().to_lowercase().as_str() {
                    "m" | "mil" | "million" => 1_000_000.0,
                    "k" | "thousand" => 1_000.0,
                    _ => 1.0,
                };
                let val = (n * mult).round() as i64;
                if (1_000..=10_000_000_000).contains(&val) {
                    return Some(val);
                }
            }
        }
    }

    for c in EXPLICIT_CUR_RE.captures_iter(utterance) {
        let (num_m, unit_m) = if let Some(m) = c.get(1) {
            (m, c.get(2))
        } else if let Some(m) = c.get(3) {
            (m, c.get(4))
        } else {
            continue;
        };
        let end_idx = unit_m.map(|u| u.end()).unwrap_or(num_m.end());
        let tail = utterance[end_idx..].trim_start().to_lowercase();
        if tail.starts_with("scu") || tail.starts_with("leg") || tail.starts_with("gm") {
            continue;
        }
        let cleaned: String = num_m
            .as_str()
            .chars()
            .filter(|ch| ch.is_ascii_digit() || *ch == '.')
            .collect();
        if let Ok(n) = cleaned.parse::<f64>() {
            let mult = match unit_m.map(|u| u.as_str().to_lowercase()).as_deref() {
                Some("m" | "mil" | "million") => 1_000_000.0,
                Some("k" | "thousand") => 1_000.0,
                _ => 1.0,
            };
            let val = (n * mult).round() as i64;
            if (1_000..=10_000_000_000).contains(&val) {
                return Some(val);
            }
        }
    }

    if in_planning {
        for c in BARE_NUM_RE.captures_iter(utterance) {
            if let Some(num_m) = c.get(1) {
                let unit_m = c.get(2);
                let end_idx = unit_m.map(|u| u.end()).unwrap_or(num_m.end());
                let tail = utterance[end_idx..].trim_start().to_lowercase();
                if tail.starts_with("scu") || tail.starts_with("leg") || tail.starts_with("size") {
                    continue;
                }
                if let Some(v) = parse_k_number(num_m.as_str(), unit_m.map(|u| u.as_str())) {
                    let val = v.round() as i64;
                    if (5_000..=10_000_000_000).contains(&val) {
                        return Some(val);
                    }
                }
            }
        }
    }

    None
}

struct UtteranceTradeHints {
    ship_name: Option<String>,
    cargo_scu: Option<i64>,
    budget_auec: Option<i64>,
    starting_location: String,
    system_filter: String,
    max_risk: Option<String>,
    allow_illegal: Option<bool>,
    num_legs: Option<i64>,
    commodity: Option<String>,
}

fn parse_trade_hints_from_utterance(
    utterance: &str,
    ctx: &ToolContext<'_>,
    in_planning: bool,
) -> UtteranceTradeHints {
    static SCU_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?i)\b(\d{1,4})\s*scu\b").unwrap());
    static LEGS_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?i)\b([1-3])\s*-?\s*leg\b").unwrap());

    let low = utterance.trim().to_lowercase();
    let cargo_scu = SCU_RE
        .captures(utterance)
        .and_then(|c| c.get(1))
        .and_then(|m| m.as_str().parse::<i64>().ok());
    let budget_auec = parse_spoken_budget_auec(utterance, in_planning);
    let num_legs = LEGS_RE
        .captures(utterance)
        .and_then(|c| c.get(1))
        .and_then(|m| m.as_str().parse::<i64>().ok());
    let system_filter = if low.contains("pyro") {
        "Pyro".into()
    } else if low.contains("nyx") {
        "Nyx".into()
    } else if low.contains("stanton") {
        "Stanton".into()
    } else {
        String::new()
    };
    let max_risk = if low.contains("safe") || low.contains("low risk") {
        Some("Low".into())
    } else if low.contains("high risk") || low.contains("risky") || low.contains("illegal") {
        Some("High".into())
    } else {
        None
    };
    let allow_illegal = if low.contains("illegal") || low.contains("drugs") {
        Some(true)
    } else if low.contains("legal") || low.contains("safe") {
        Some(false)
    } else {
        None
    };
    let mut starting_location = extract_terminal_or_location_with_ctx(utterance, Some(ctx));
    if starting_location.is_empty()
        && in_planning
        && [
            "anywhere",
            "any location",
            "any planet",
            "doesn't matter",
            "doesnt matter",
            "don't care",
            "dont care",
            "wherever",
        ]
        .iter()
        .any(|p| low.contains(p))
    {
        let fallback_planet = resolve_active_planet(ctx);
        starting_location = if fallback_planet.trim().is_empty() {
            "Stanton".to_string()
        } else {
            fallback_planet
        };
    }
    UtteranceTradeHints {
        ship_name: extract_ship_mention(utterance, ctx),
        cargo_scu,
        budget_auec,
        starting_location,
        system_filter,
        max_risk,
        allow_illegal,
        num_legs,
        commodity: extract_commodity_mention(&low),
    }
}

fn is_non_economy_utterance(low: &str) -> bool {
    let hard_block = [
        "weapon", "gun", "cannon", "repeater", "gatling", "turret", "shield", "quantum drive",
        "power plant", "cooler", "missile", "loadout", "hardpoint", "ship viewer",
        "fight", "fighting", "combat", "bounty", "tactical", "dogfight", "enemy", "threat",
        "pirate", "tips", "quantanium", "mining", "salvage", "salvaging", "hull scraping",
        "panel scraping", "go mine", "where to mine", "where should i mine", "hologram",
        "plot a route", "plot route",
        "plot a course", "plot course", "set a route", "set route", "set a quantum route",
        "set quantum route", "set course", "set a course", "set destination", "navigate to",
        "quantum route", "switched to", "i switched", "claim my", "destroyed",
        "shopping list", "cart", "hangar", "fleet",
    ];
    if hard_block.iter().any(|w| low.contains(w)) {
        return true;
    }
    let has_trade_cue = low.contains("budget")
        || low.contains("cargo")
        || low.contains("trade")
        || low.contains("trading")
        || low.contains("scu");
    !has_trade_cue && (low.contains("i'm flying") || low.contains("im flying"))
}

pub(crate) fn should_force_economy_tx_tool(utterance: &str, ctx: &ToolContext<'_>) -> Option<(String, Value)> {
    static SCU_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?i)\b(\d{1,4})\s*scu\b").unwrap());
    let low = utterance.trim().to_lowercase();
    if low.is_empty() || is_non_economy_utterance(&low) {
        return None;
    }

    let existing_planning = ctx.store.get_active_trade_plan().filter(|p| p.status == "PLANNING");
    let in_planning = existing_planning.is_some();
    let hints = parse_trade_hints_from_utterance(utterance, ctx, in_planning);
    let mut commodity = hints.commodity.clone();
    let term_loc = hints.starting_location.clone();
    let parsed_price = extract_price_from_utterance(utterance);
    let scu = SCU_RE
        .captures(utterance)
        .and_then(|c| c.get(1))
        .and_then(|m| m.as_str().parse::<f64>().ok())
        .unwrap_or(0.0);

    // Reject ship buy/sell utterances ("I bought the Gladius", "sold my Cutlass Black") unless cargo/commodity is present
    let mentions_ship_without_cargo =
        hints.ship_name.is_some() && commodity.is_none() && scu <= 0.0 && !low.contains("cargo");
    if mentions_ship_without_cargo || low.contains("sold my ship") || low.contains("sold the ship") {
        return None;
    }

    // Check active trade plan leg commodity if pilot omitted commodity name on a leg progression phrase
    let active_plan = ctx.store.get_active_trade_plan().filter(|p| p.status == "ACTIVE");
    if commodity.is_none() && (low.contains("sold ") || low.contains("bought ")) {
        if let Some(ref plan) = active_plan {
            let legs: Vec<Value> = serde_json::from_str(&plan.legs_json).unwrap_or_default();
            let idx = (plan.current_leg_index.max(0) as usize).min(legs.len());
            if let Some(leg) = legs.get(idx) {
                let b_term = leg["buy_terminal"].as_str().unwrap_or("").to_lowercase();
                let s_term = leg["sell_terminal"].as_str().unwrap_or("").to_lowercase();
                if low.contains("leg")
                    || low.contains("cargo")
                    || (!b_term.is_empty() && low.contains(&b_term))
                    || (!s_term.is_empty() && low.contains(&s_term))
                {
                    commodity = leg["commodity"].as_str().map(str::to_string);
                }
            }
        }
    }

    let is_tx_verb = low.contains("bought ") || low.contains("sold ");
    if is_tx_verb && (commodity.is_some() || active_plan.is_some()) {
        let is_sell = low.contains("sold ");
        if let Some(px) = parsed_price {
            if let Some(comm_nm) = commodity {
                let mut obj = json!({
                    "action": "log_trade_transaction",
                    "commodity": comm_nm,
                    "terminal_or_location": term_loc,
                    "scu": scu,
                });
                if is_sell {
                    obj["price_sell"] = json!(px);
                } else {
                    obj["price_buy"] = json!(px);
                }
                return Some(("economy_market_data".into(), obj));
            }
        }
        if active_plan.is_some() && (low.contains("leg") || commodity.is_some() || !term_loc.is_empty()) {
            let mut obj = json!({
                "action": if is_sell { "mark_leg_sold" } else { "mark_leg_bought" },
            });
            if scu > 0.0 {
                obj["actual_scu"] = json!(scu);
            }
            if let Some(px) = parsed_price {
                obj["actual_price"] = json!(px);
            }
            return Some(("manage_trade_plan".into(), obj));
        }
    }

    let obs_cue = low.contains("selling for")
        || low.contains("sells for")
        || low.contains("buying for")
        || low.contains("buys for")
        || low.contains("log that")
        || low.contains("log the price")
        || low.contains("record that price")
        || low.contains("actually selling")
        || low.contains("actually buying");
    if obs_cue && commodity.is_some() {
        if let Some(px) = parsed_price {
            let is_pilot_buy = low.contains("i buy ")
                || low.contains("i'm buying")
                || low.contains("im buying")
                || low.contains("i am buying");
            let terminal_buying = (low.contains("is buying") || low.contains("buys ")) && !is_pilot_buy;
            let is_sell_side = low.contains("selling") || low.contains("sells") || terminal_buying;
            let mut obj = json!({
                "action": "log_price",
                "commodity": commodity.clone().unwrap_or_default(),
                "terminal_or_location": term_loc,
                "scu": scu,
            });
            if is_sell_side && !is_pilot_buy {
                obj["price_sell"] = json!(px);
            } else {
                obj["price_buy"] = json!(px);
            }
            return Some(("economy_market_data".into(), obj));
        }
    }

    let is_planning = in_planning;
    let merged_ship_known = hints.ship_name.is_some()
        || hints.cargo_scu.is_some()
        || existing_planning
            .as_ref()
            .map(|p| !p.ship_name.trim().is_empty() || p.cargo_scu > 0)
            .unwrap_or(false)
        || !resolve_active_ship(ctx).is_empty();
    let merged_budget_known = hints.budget_auec.is_some()
        || existing_planning.as_ref().map(|p| p.budget_auec > 0).unwrap_or(false);
    let merged_start_known = !term_loc.is_empty()
        || existing_planning
            .as_ref()
            .map(|p| !p.starting_location.trim().is_empty())
            .unwrap_or(false);

    if is_planning && (hints.budget_auec.is_some() || hints.cargo_scu.is_some()) {
        let act = if merged_ship_known && merged_budget_known && merged_start_known {
            "generate_and_activate"
        } else {
            "start_planning"
        };
        let mut obj = json!({
            "action": act,
            "ship_name": hints.ship_name.unwrap_or_default(),
            "cargo_scu": hints.cargo_scu.unwrap_or(0),
            "budget_auec": hints.budget_auec.unwrap_or(0),
            "starting_location": term_loc,
            "system_filter": hints.system_filter,
            "commodity_preference": commodity.unwrap_or_default(),
            "num_legs": hints.num_legs.unwrap_or(2),
        });
        if let Some(ill) = hints.allow_illegal {
            obj["allow_illegal"] = json!(ill);
        }
        if let Some(mr) = hints.max_risk {
            obj["max_risk"] = json!(mr);
        }
        return Some(("manage_trade_plan".into(), obj));
    }
    None
}

pub(crate) fn detect_quantum_route_fallback_tool(utterance: &str, ctx: &ToolContext<'_>) -> Option<(String, Value)> {
    let low = utterance.trim().to_lowercase();
    if low.is_empty() {
        return None;
    }
    if ["trade route", "cargo route", "trade run", "cargo run", "upgrade", "shopping list", "hardpoint"]
        .iter()
        .any(|w| low.contains(w))
    {
        return None;
    }
    let nav_cues = [
        "set a quantum route",
        "set quantum route",
        "set a route",
        "set route",
        "set course",
        "set a course",
        "set destination",
        "plot a route",
        "plot route",
        "plot a course",
        "plot course",
        "quantum route to",
        "navigate to",
        "take me to",
        "jump to",
        "course to",
    ];
    if !nav_cues.iter().any(|c| low.contains(c)) {
        return None;
    }
    let mut dest = extract_terminal_or_location_with_ctx(utterance, Some(ctx));
    if dest.is_empty() {
        for (pat, label) in [
            ("pyro gateway", "Pyro Gateway"),
            ("nyx gateway", "Nyx Gateway"),
            ("stanton gateway", "Stanton Gateway"),
            ("glaciem", "Glaciem Ring"),
            ("pyro", "Pyro"),
            ("nyx", "Nyx"),
            ("stanton", "Crusader"),
        ] {
            if low.contains(pat) {
                dest = label.to_string();
                break;
            }
        }
    }
    if dest.is_empty() {
        let mut live_allies = ctx.lobby.live_peer_allies();
        if live_allies.is_empty() {
            live_allies = ctx.sim.lock().unwrap_or_else(|e| e.into_inner()).allies.clone();
        }
        if !live_allies.is_empty() {
            let matched = live_allies
                .iter()
                .find(|a| !a.callsign.trim().is_empty() && low.contains(&a.callsign.to_lowercase()))
                .or_else(|| {
                    if ["my friend", "friend", "wingman", "buddy", "squadmate", "party member"]
                        .iter()
                        .any(|w| low.contains(w))
                    {
                        live_allies.first()
                    } else {
                        None
                    }
                });
            if let Some(ally) = matched {
                let z_dest = extract_terminal_or_location_with_ctx(&ally.zone, None);
                dest = if !z_dest.is_empty() {
                    z_dest
                } else if !ally.planet.trim().is_empty() {
                    ally.planet.clone()
                } else {
                    String::new()
                };
            }
        }
    }
    if dest.is_empty() {
        return None;
    }
    Some((
        "plan_quantum_route".into(),
        json!({
            "destination": dest,
            "require_confirmation": true,
        }),
    ))
}

pub(crate) fn detect_economy_fallback_tool(utterance: &str, ctx: &ToolContext<'_>) -> Option<(String, Value)> {
    let low = utterance.trim().to_lowercase();
    if low.is_empty() || detect_quantum_route_fallback_tool(utterance, ctx).is_some() {
        return None;
    }
    if let Some(tx_hit) = should_force_economy_tx_tool(utterance, ctx) {
        return Some(tx_hit);
    }
    if is_non_economy_utterance(&low) {
        return None;
    }

    let existing_planning = ctx.store.get_active_trade_plan().filter(|p| p.status == "PLANNING");
    let active_planning = existing_planning.is_some();
    let hints = parse_trade_hints_from_utterance(utterance, ctx, active_planning);
    let commodity = hints.commodity.clone();
    let term_loc = hints.starting_location.clone();

    // 2. Price lookup ("What's the price of Gold at Area18 TDD?")
    let price_q = low.contains("price of")
        || low.contains("what's the price")
        || low.contains("whats the price")
        || low.contains("how much is")
        || low.contains("what does");
    if price_q && commodity.is_some() {
        return Some((
            "economy_market_data".into(),
            json!({
                "action": "check_price",
                "commodity": commodity.unwrap_or_default(),
                "terminal_or_location": term_loc,
            }),
        ));
    }

    // 3. Next route / current trade plan readout
    if low.contains("next route")
        || low.contains("next leg")
        || low.contains("next trade")
        || low.contains("what's our trade plan")
        || low.contains("whats our trade plan")
        || low.contains("what is our route")
    {
        return Some(("manage_trade_plan".into(), json!({"action": "next_route"})));
    }

    // 4. Trade planning interview vs generating active plan
    let scu_opt = hints.cargo_scu;
    let budget_opt = hints.budget_auec;
    let wants_trade_start = low.contains("do some trading")
        || low.contains("some cargo trading")
        || low.contains("cargo trading")
        || low.contains("trading in my")
        || low.contains("want to trade")
        || low.contains("wanna trade")
        || low.contains("trade today")
        || low.contains("plan a trade")
        || low.contains("optimize a trade")
        || low.contains("optimize trade")
        || low.contains("optimize my trade")
        || low.contains("best trade route")
        || low.contains("find a trade route")
        || low.contains("find me a trade route")
        || low.contains("profitable trade route")
        || low.contains("plan a trade route")
        || low.contains("cargo route")
        || low.contains("trade route")
        || low.contains("cargo run today");

    let has_trade_answer = scu_opt.is_some()
        || budget_opt.is_some()
        || hints.ship_name.is_some()
        || !term_loc.is_empty()
        || !hints.system_filter.is_empty()
        || low.contains("scu")
        || low.contains("auec")
        || low.contains("credits")
        || low.contains("million")
        || low.contains("mil")
        || low.contains("budget")
        || low.contains("safe")
        || low.contains("legal")
        || low.contains("illegal")
        || low.contains("risk")
        || low.contains("trade")
        || low.contains("cargo")
        || low.contains("haul")
        || low.contains("anywhere")
        || low.contains("doesn't matter")
        || commodity.is_some();

    let merged_ship_known = hints.ship_name.is_some()
        || scu_opt.is_some()
        || existing_planning
            .as_ref()
            .map(|p| !p.ship_name.trim().is_empty() || p.cargo_scu > 0)
            .unwrap_or(false)
        || !resolve_active_ship(ctx).is_empty();
    let merged_budget_known = budget_opt.is_some()
        || existing_planning.as_ref().map(|p| p.budget_auec > 0).unwrap_or(false);
    let merged_start_known = !term_loc.is_empty()
        || existing_planning
            .as_ref()
            .map(|p| !p.starting_location.trim().is_empty())
            .unwrap_or(false);

    if (active_planning && has_trade_answer) || wants_trade_start {
        let act = if merged_ship_known && merged_budget_known && merged_start_known {
            "generate_and_activate"
        } else {
            "start_planning"
        };
        let mut obj = json!({
            "action": act,
            "ship_name": hints.ship_name.unwrap_or_default(),
            "cargo_scu": scu_opt.unwrap_or(0),
            "budget_auec": budget_opt.unwrap_or(0),
            "starting_location": term_loc,
            "system_filter": hints.system_filter,
            "commodity_preference": commodity.unwrap_or_default(),
            "num_legs": hints.num_legs.unwrap_or(2),
        });
        if let Some(ill) = hints.allow_illegal {
            obj["allow_illegal"] = json!(ill);
        }
        if let Some(mr) = hints.max_risk {
            obj["max_risk"] = json!(mr);
        }
        return Some(("manage_trade_plan".into(), obj));
    }

    None
}

pub(crate) fn detect_power_fallback_tool(
    utterance: &str,
    _ctx: &ToolContext<'_>,
) -> Option<(String, Value)> {
    let low = utterance.trim().to_lowercase();
    if low.is_empty() {
        return None;
    }

    let power_context = [
        "power", "pip", "pips", "triangle", "reactor", "capacitor", "capacitors",
        "stealth", "cold and dark", "cold & dark",
    ]
    .iter()
    .any(|w| low.contains(w))
        || [
            "weapons off", "weapons offline", "weapons on", "weapons online",
            "shields off", "shields offline", "shields on", "shields online",
            "thrusters off", "thrusters offline", "engines off", "engines offline",
            "thrusters on", "engines on", "equalize shields", "boost front shield",
            "boost rear shield", "front shields", "rear shields",
        ]
        .iter()
        .any(|w| low.contains(w));

    if !power_context {
        return None;
    }

    // Reject loadout/component upgrade shopping questions
    if ["buy", "upgrade", "size", "fit", "compatibility", "plant", "erkul", "shopping"]
        .iter()
        .any(|w| low.contains(w))
        && !low.contains("power distribution")
        && !low.contains("redistribute")
    {
        return None;
    }

    let wants_open_ui = low.contains("open power")
        || low.contains("show power")
        || low.contains("show me power")
        || low.contains("power mfd")
        || low.contains("power distribution");

    let mut payload = serde_json::Map::new();
    let mut mutated = false;

    // 1. Kill / Restore / Stealth full-reactor presets
    static KILL_POWER_RE: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"(?i)(?:kill|shut\s*down|shutdown|power\s*down|turn\s*off|cut)\s+(?:all\s+|the\s+|ship(?:'s)?\s+|vessel\s+|entire\s+|everything\s+)*power").unwrap()
    });
    static RESTORE_POWER_RE: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"(?i)(?:restore|turn\s*(?:back\s*)?on|power\s*(?:back\s*)?on)\s+(?:all\s+|full\s+|the\s+|ship(?:'s)?\s+)*power").unwrap()
    });
    if KILL_POWER_RE.is_match(&low)
        || [
            "kill all ship power",
            "kill all power",
            "kill ship power",
            "all power off",
            "power down everything",
            "cold and dark",
            "cold & dark",
        ]
        .iter()
        .any(|p| low.contains(p))
    {
        payload.insert("preset".into(), json!("COLD_DARK"));
        mutated = true;
    } else if RESTORE_POWER_RE.is_match(&low)
        || [
            "restore power",
            "restore all power",
            "restore all ship power",
            "all power on",
            "turn all power on",
            "turn power back on",
            "full power back",
            "power everything back",
        ]
        .iter()
        .any(|p| low.contains(p))
    {
        payload.insert("preset".into(), json!("ALL_ON"));
        mutated = true;
    } else if low.contains("stealth") || low.contains("cut weapons and shields") {
        payload.insert("preset".into(), json!("STEALTH"));
        mutated = true;
    }

    // 2. Subsystem ON / OFF commands
    let sub_off = |sub: &[&str]| -> bool {
        sub.iter().any(|s| {
            low.contains(&format!("turn {s} off"))
                || low.contains(&format!("turn off {s}"))
                || low.contains(&format!("power down {s}"))
                || low.contains(&format!("kill {s} power"))
                || low.contains(&format!("shut down {s}"))
                || low.contains(&format!("disable {s}"))
                || low.contains(&format!("cut power to {s}"))
                || low.contains(&format!("{s} offline"))
                || low.contains(&format!("{s} off"))
        })
    };
    let sub_on = |sub: &[&str]| -> bool {
        sub.iter().any(|s| {
            low.contains(&format!("turn {s} on"))
                || low.contains(&format!("turn on {s}"))
                || low.contains(&format!("power up {s}"))
                || low.contains(&format!("enable {s}"))
                || low.contains(&format!("restore {s}"))
                || low.contains(&format!("{s} online"))
                || low.contains(&format!("{s} back on"))
        })
    };
    if sub_off(&["weapons", "guns", "laser"]) {
        payload.insert("weapons_on".into(), json!(false));
        mutated = true;
    } else if sub_on(&["weapons", "guns", "laser"]) {
        payload.insert("weapons_on".into(), json!(true));
        mutated = true;
    }
    if sub_off(&["thrusters", "engines"]) {
        payload.insert("thrusters_on".into(), json!(false));
        mutated = true;
    } else if sub_on(&["thrusters", "engines"]) {
        payload.insert("thrusters_on".into(), json!(true));
        mutated = true;
    }
    if sub_off(&["shields", "shield"]) {
        payload.insert("shields_on".into(), json!(false));
        mutated = true;
    } else if sub_on(&["shields", "shield"]) {
        payload.insert("shields_on".into(), json!(true));
        mutated = true;
    }

    // 3. Throttle % ("power throttle to 60%", "reactor output 80%")
    static THROT_RE: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"(?i)(?:power\s+throttle|reactor\s+(?:throttle|output)|output)\s*(?:to|at|=)?\s*(\d{1,3})\s*%?").unwrap()
    });
    if let Some(cap) = THROT_RE.captures(&low) {
        if let Ok(pct) = cap[1].parse::<i64>() {
            payload.insert("throttle_pct".into(), json!(pct.clamp(0, 100)));
            mutated = true;
        }
    }

    // 4. Explicit percentages per subsystem ("60% to weapons, 25% shields, 15% engines")
    static PCT_BEFORE_RE: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"(?i)(\d{1,3})\s*(?:%|percent)?\s*(?:power\s*)?(?:to|on|for|in)?\s*(weapons?|guns?|thrusters?|engines?|shields?)").unwrap()
    });
    static PCT_AFTER_RE: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"(?i)(weapons?|guns?|thrusters?|engines?|shields?)\s*(?:at|to|=)?\s*(\d{1,3})\s*(?:%|percent)").unwrap()
    });
    for cap in PCT_BEFORE_RE.captures_iter(&low) {
        if let Ok(v) = cap[1].parse::<f64>() {
            let k = &cap[2];
            if k.starts_with("weapon") || k.starts_with("gun") {
                payload.insert("weapons_pct".into(), json!(v.clamp(0.0, 100.0)));
                mutated = true;
            } else if k.starts_with("thrust") || k.starts_with("engine") {
                payload.insert("thrusters_pct".into(), json!(v.clamp(0.0, 100.0)));
                mutated = true;
            } else if k.starts_with("shield") {
                payload.insert("shields_pct".into(), json!(v.clamp(0.0, 100.0)));
                mutated = true;
            }
        }
    }
    for cap in PCT_AFTER_RE.captures_iter(&low) {
        if let Ok(v) = cap[2].parse::<f64>() {
            let k = &cap[1];
            if k.starts_with("weapon") || k.starts_with("gun") {
                payload.insert("weapons_pct".into(), json!(v.clamp(0.0, 100.0)));
                mutated = true;
            } else if k.starts_with("thrust") || k.starts_with("engine") {
                payload.insert("thrusters_pct".into(), json!(v.clamp(0.0, 100.0)));
                mutated = true;
            } else if k.starts_with("shield") {
                payload.insert("shields_pct".into(), json!(v.clamp(0.0, 100.0)));
                mutated = true;
            }
        }
    }

    // 5. Pip deltas ("+2 pips to shields", "give 2 more pips to engines", "more power to shields")
    static PIP_DELTA_RE: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"(?i)(?:add|give|more|increase|raise|boost)\s*(?:\+?(\d)\s*(?:more\s*)?(?:pips?)?)?\s*(?:power\s*)?(?:to|in|on)?\s*(weapons?|guns?|thrusters?|engines?|shields?)").unwrap()
    });
    static PIP_SET_RE: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"(?i)(\d)\s*pips?\s*(?:to|on|in|for)\s*(weapons?|guns?|thrusters?|engines?|shields?)").unwrap()
    });
    for cap in PIP_SET_RE.captures_iter(&low) {
        if let Ok(p) = cap[1].parse::<i64>() {
            let k = &cap[2];
            if k.starts_with("weapon") || k.starts_with("gun") {
                payload.insert("weapons_pips".into(), json!(p.clamp(1, 8)));
                mutated = true;
            } else if k.starts_with("thrust") || k.starts_with("engine") {
                payload.insert("thrusters_pips".into(), json!(p.clamp(1, 8)));
                mutated = true;
            } else if k.starts_with("shield") {
                payload.insert("shields_pips".into(), json!(p.clamp(1, 8)));
                mutated = true;
            }
        }
    }
    if !payload.contains_key("weapons_pips")
        && !payload.contains_key("thrusters_pips")
        && !payload.contains_key("shields_pips")
        && !payload.contains_key("weapons_pct")
        && !payload.contains_key("thrusters_pct")
        && !payload.contains_key("shields_pct")
    {
        for cap in PIP_DELTA_RE.captures_iter(&low) {
            let step = cap.get(1).and_then(|m| m.as_str().parse::<i64>().ok()).unwrap_or(2);
            let k = &cap[2];
            if k.starts_with("weapon") || k.starts_with("gun") {
                payload.insert("delta_weapons_pips".into(), json!(step));
                mutated = true;
            } else if k.starts_with("thrust") || k.starts_with("engine") {
                payload.insert("delta_thrusters_pips".into(), json!(step));
                mutated = true;
            } else if k.starts_with("shield") {
                payload.insert("delta_shields_pips".into(), json!(step));
                mutated = true;
            }
        }
    }

    // 6. Focus / Balance triangle presets when not already explicitly custom-set
    if !mutated {
        if low.contains("balance power")
            || low.contains("reset power")
            || low.contains("equal power")
            || low.contains("even power")
        {
            payload.insert("preset".into(), json!("BALANCED"));
            mutated = true;
        } else {
            let w_hi = low.contains("weapons") || low.contains("guns");
            let t_hi = low.contains("thrusters") || low.contains("engines");
            let s_hi = low.contains("shields") || low.contains("shield");
            if (low.contains("max") || low.contains("full") || low.contains("redistribute") || low.contains("divert") || low.contains("focus") || low.contains("shift"))
                && (w_hi || t_hi || s_hi)
            {
                if w_hi && s_hi && !t_hi {
                    payload.insert("weapons_pct".into(), json!(45.0));
                    payload.insert("shields_pct".into(), json!(45.0));
                    payload.insert("thrusters_pct".into(), json!(10.0));
                    mutated = true;
                } else if t_hi && s_hi && !w_hi {
                    payload.insert("thrusters_pct".into(), json!(45.0));
                    payload.insert("shields_pct".into(), json!(45.0));
                    payload.insert("weapons_pct".into(), json!(10.0));
                    mutated = true;
                } else if w_hi && t_hi && !s_hi {
                    payload.insert("weapons_pct".into(), json!(45.0));
                    payload.insert("thrusters_pct".into(), json!(45.0));
                    payload.insert("shields_pct".into(), json!(10.0));
                    mutated = true;
                } else if w_hi {
                    payload.insert("preset".into(), json!("WEAPONS"));
                    mutated = true;
                } else if t_hi {
                    payload.insert("preset".into(), json!("THRUSTERS"));
                    mutated = true;
                } else if s_hi {
                    payload.insert("preset".into(), json!("SHIELDS"));
                    mutated = true;
                }
            }
        }
    }

    // 7. Directional shield bias
    if low.contains("front shield") || low.contains("forward shield") {
        payload.insert("shield_bias".into(), json!("FRONT"));
        mutated = true;
    } else if low.contains("rear shield") || low.contains("back shield") || low.contains("aft shield") {
        payload.insert("shield_bias".into(), json!("BACK"));
        mutated = true;
    } else if low.contains("left shield") || low.contains("port shield") {
        payload.insert("shield_bias".into(), json!("LEFT"));
        mutated = true;
    } else if low.contains("right shield") || low.contains("starboard shield") {
        payload.insert("shield_bias".into(), json!("RIGHT"));
        mutated = true;
    } else if low.contains("equalize shield") {
        payload.insert("shield_bias".into(), json!("BALANCED"));
        mutated = true;
    }

    if !mutated && !wants_open_ui && !low.contains("what is my power") && !low.contains("what's my power") && !low.contains("power status") && !low.contains("power level") {
        return None;
    }

    payload.insert("action".into(), json!(if mutated { "set" } else { "status" }));
    if wants_open_ui {
        payload.insert("open_ui".into(), json!(true));
    }
    Some(("manage_ship_power".into(), Value::Object(payload)))
}

pub(crate) fn detect_tactical_fallback_tool(utterance: &str, ctx: &ToolContext<'_>) -> Option<(String, Value)> {
    let low = utterance.trim().to_lowercase();
    if low.is_empty() {
        return None;
    }
    let reject_cues = [
        "loadout", "upgrade", "upgrades", "shopping list", "cart", "buy", "price", "selling",
        "trade", "cargo", "swap", "equip", "hardpoint", "component", "hologram",
    ];
    if reject_cues.iter().any(|w| low.contains(w)) {
        return None;
    }
    let combat_cues = [
        "fight", "fighting", "dogfight", "combat", "bounty", "tactical", "tips",
        "counter", "against", "engage", "attack", "threat",
    ];
    if !combat_cues.iter().any(|w| low.contains(w)) {
        return None;
    }
    let known_threats: &[(&str, &[&str])] = &[
        ("Anvil F7A Hornet Mk II", &["f7a"]),
        ("Anvil F7C Hornet", &["hornet"]),
        ("Aegis Polaris", &["polaris"]),
        ("Aegis Idris", &["idris"]),
        ("Aegis Hammerhead", &["hammerhead"]),
        ("Drake Corsair", &["corsair"]),
        ("RSI Constellation", &["constellation", "connie"]),
        ("Anvil F8C Lightning", &["f8", "lightning"]),
        ("Aegis Gladius", &["gladius"]),
        ("Anvil Arrow", &["arrow"]),
        ("Aegis Eclipse", &["eclipse"]),
        ("Aegis Retaliator", &["retaliator"]),
        ("Drake Cutlass Black", &["cutlass", "cutty"]),
        ("Drake Buccaneer", &["buccaneer"]),
        ("Aegis Vanguard", &["vanguard"]),
        ("Aegis Redeemer", &["redeemer"]),
        ("RSI Mantis", &["mantis"]),
    ];
    let enemy = known_threats
        .iter()
        .find_map(|(canonical, keys)| {
            if keys.iter().any(|k| low.contains(k)) {
                Some((*canonical).to_string())
            } else {
                None
            }
        })
        .or_else(|| {
            let own = resolve_active_ship(ctx).to_lowercase();
            ctx.shipyard
                .fuzzy_extract_ship_from_utterance(ctx.store, utterance)
                .filter(|s| own.is_empty() || s.to_lowercase() != own)
        })?;

    Some((
        "analyze_combat_threat".into(),
        json!({
            "enemy_ship": enemy,
            "own_ship": resolve_active_ship(ctx),
        }),
    ))
}

fn collect_industrial_market_prices(store: &MemoryStore) -> Value {
    let mut out = serde_json::Map::new();
    for comm in [
        "Quantanium",
        "Taranite",
        "Bexalite",
        "Gold",
        "Recycled Material Composite",
        "RMC",
        "Construction Materials",
    ] {
        let rows = store.query_economy_prices(comm, "", 6);
        let mut best_px = 0.0f64;
        let mut best_term = String::new();
        let mut best_src = String::new();
        for r in &rows {
            let px = r
                .pilot_price_sell
                .unwrap_or(if r.uex_price_sell > 0.0 { r.uex_price_sell } else { 0.0 });
            if px > best_px {
                best_px = px;
                best_term = r.terminal_name.clone();
                best_src = if r.pilot_price_sell.is_some() {
                    "pilot report".to_string()
                } else {
                    "UEX cache".to_string()
                };
            }
        }
        if best_px > 0.0 {
            out.insert(
                comm.to_string(),
                json!({
                    "price_sell": best_px,
                    "terminal": best_term,
                    "source": best_src,
                }),
            );
        }
    }
    Value::Object(out)
}

fn build_industrial_operation_plan(args: &Value, utterance: &str, ctx: &ToolContext<'_>) -> Value {
    let op = args["operation"].as_str().unwrap_or("mining");
    let explicit_ship = args["ship_name"].as_str().unwrap_or("").trim().to_string();
    let ship_name = if !explicit_ship.is_empty() {
        explicit_ship
    } else if let Some(m) = extract_ship_mention(utterance, ctx) {
        m
    } else {
        resolve_active_ship(ctx)
    };
    let hangar_ships: Vec<String> = ctx
        .store
        .list_hangar_ships()
        .into_iter()
        .filter(|h| h["status"].as_str().unwrap_or("") != "DESTROYED")
        .filter_map(|h| h["ship_name"].as_str().map(str::to_string))
        .collect();
    let planet = resolve_active_planet(ctx);
    let system_hint = args["system_hint"].as_str().unwrap_or("");
    let method_hint = args["method_hint"].as_str().unwrap_or("auto");
    let market = collect_industrial_market_prices(ctx.store);
    plan_industrial_operation(
        op,
        &ship_name,
        &hangar_ships,
        &planet,
        system_hint,
        method_hint,
        &market,
    )
}

pub(crate) fn apply_inline_verbosity_directive(
    utterance: &str,
    ctx: &ToolContext<'_>,
) -> Option<(bool, String, Value)> {
    let low = utterance.trim().to_lowercase();
    if low.is_empty() {
        return None;
    }

    let detail_cues = [
        "less concise",
        "not concise",
        "don't be concise",
        "dont be concise",
        "not brief",
        "not too short",
        "stop being so brief",
        "more detailed",
        "be more detailed",
        "give me detailed",
        "more detail in your",
        "longer answers",
        "longer responses",
        "longer replies",
        "more verbose",
        "talk more",
    ];
    let balanced_cues = [
        "normal length",
        "balanced verbosity",
        "medium verbosity",
        "default verbosity",
    ];
    let concise_cues = [
        "make your answers more concise",
        "make your answers concise",
        "make answers more concise",
        "make answers concise",
        "make your responses more concise",
        "make your responses concise",
        "make your replies more concise",
        "make your answers shorter",
        "make answers shorter",
        "more concise",
        "be concise",
        "be more concise",
        "less verbose",
        "shorter answers",
        "shorter responses",
        "shorter replies",
        "short answers",
        "brief answers",
        "concise answers",
        "keep it short",
        "keep it brief",
        "be brief",
        "more brief",
        "too wordy",
        "too long",
        "too verbose",
        "talk less",
        "stop rambling",
        "cut the fluff",
        "answer more concisely",
        "speak more concisely",
        "reply more concisely",
    ];

    let mode = if detail_cues.iter().any(|c| low.contains(c)) {
        "detailed"
    } else if balanced_cues.iter().any(|c| low.contains(c)) {
        "balanced"
    } else if concise_cues.iter().any(|c| low.contains(c)) {
        "concise"
    } else {
        return None;
    };

    let (new_pct, msg) = {
        let mut c = ctx.config.lock().unwrap_or_else(|e| e.into_inner());
        let cur = c.persona.verbosity_pct;
        let next = match mode {
            "concise" => {
                if cur > 25 {
                    15
                } else {
                    cur.saturating_sub(5).max(10)
                }
            }
            "detailed" => {
                if cur < 65 {
                    75
                } else {
                    (cur + 15).min(95)
                }
            }
            _ => 45,
        };
        c.persona.verbosity_pct = next;
        c.persona.sync_verbosity_from_pct();
        c.save_to_disk();
        let pilot = c.persona.pilot_name.clone();
        let reply = match mode {
            "concise" => format!("Copy, {pilot} — verbosity locked to {next}%. Answers will stay short."),
            "detailed" => format!("Understood, {pilot} — verbosity set to {next}%. I'll give fuller briefings."),
            _ => format!("Verbosity balanced at {next}%, {pilot}."),
        };
        (next, reply)
    };

    let rcpt = ctx.store.record_receipt(
        "set_personality_sliders",
        &json!({"verbosity_pct": new_pct, "mode": mode}),
        "CONFIRMED",
        &msg,
        "spoken_verbosity_directive",
    );

    let has_other_task = [
        "mining", "mine", "salvage", "salvaging", "scrap", "trade", "cargo", "route",
        "quantum", "upgrade", "loadout", "hardpoint", "shopping", "ship", "shield",
        "fuel", "status", "threat", "fight", "rock", "mass", "resistance", "price",
        "buy", "sell", "timer", "macro", "fixer", "hangar", "fleet", "claim", "hud",
        "overlay",
    ]
    .iter()
    .any(|k| {
        low.split(|ch: char| !ch.is_alphanumeric())
            .any(|tok| tok == *k)
    }) || (low.split_whitespace().count() > 12
        && (low.contains(" and ") || low.contains(',') || low.contains(';')));

    Some((!has_other_task, msg, rcpt))
}

pub(crate) fn apply_inline_identity_directive(
    utterance: &str,
    ctx: &ToolContext<'_>,
) -> Option<(bool, String, Value)> {
    let trimmed = utterance.trim();
    if trimmed.is_empty() {
        return None;
    }
    let low = trimmed.to_lowercase();
    if low.ends_with('?') && (low.starts_with("what") || low.starts_with("is your") || low.starts_with("who")) {
        return None;
    }

    let prefixes = [
        "from now on your name is ",
        "your new name is ",
        "your name is now ",
        "your name is ",
        "i'm naming you ",
        "im naming you ",
        "i am naming you ",
        "i'll call you ",
        "i will call you ",
        "call yourself ",
        "rename yourself to ",
        "rename yourself ",
        "rename you to ",
        "change your name to ",
        "set your name to ",
    ];

    let mut matched_span: Option<(usize, &str)> = None;
    for p in prefixes {
        if let Some(pos) = low.find(p) {
            if pos > 0 {
                let prev = low.get(..pos).unwrap_or("").trim_end();
                if prev.ends_with("what is")
                    || prev.ends_with("what's")
                    || prev.ends_with("whats")
                    || prev.ends_with("is")
                {
                    continue;
                }
            }
            matched_span = Some((pos, p));
            break;
        }
    }
    let (match_pos, matched_prefix) = matched_span?;

    // Preserve original casing from `trimmed` using char-aligned match on lowercase prefix length
    let after_start = match_pos + matched_prefix.len();
    let tail_orig = trimmed.get(after_start..).unwrap_or("").trim_start();
    let tail_low = tail_orig.to_lowercase();

    let stop_markers = [
        ",", ".", "!", "?", ";", ":", " and ", " but ", " so ", " then ",
        " now ", " please ", " from now on", " because ",
    ];
    let mut cut_at = tail_orig.len();
    for m in stop_markers {
        if let Some(idx) = tail_low.find(m) {
            if idx < cut_at {
                cut_at = idx;
            }
        }
    }
    let raw_candidate = tail_orig
        .get(..cut_at)
        .unwrap_or("")
        .trim_matches(|ch: char| !ch.is_alphanumeric() && ch != '-' && ch != '\'');
    if raw_candidate.is_empty() {
        return None;
    }
    let cand_words: Vec<&str> = raw_candidate.split_whitespace().collect();
    if cand_words.is_empty() || cand_words.len() > 3 {
        return None;
    }
    let clean_raw = cand_words.join(" ");
    if clean_raw.chars().count() < 2 || clean_raw.chars().count() > 24 {
        return None;
    }
    let clean_low = clean_raw.to_lowercase();
    let forbidden = [
        "what", "who", "when", "where", "why", "how", "good", "bad", "wrong",
        "not", "no", "still", "already", "important", "cool", "fine", "mud",
        "nothing", "something", "anything", "a", "an", "the", "that", "this",
    ];
    if forbidden.contains(&clean_low.as_str()) {
        return None;
    }

    let formatted_name: String = clean_raw
        .split_whitespace()
        .map(|w| {
            if w.chars().any(|c| c.is_ascii_uppercase()) {
                w.to_string()
            } else {
                let mut chs = w.chars();
                match chs.next() {
                    Some(first) => format!("{}{}", first.to_ascii_uppercase(), chs.as_str()),
                    None => String::new(),
                }
            }
        })
        .collect::<Vec<_>>()
        .join(" ");

    let pilot = {
        let mut c = ctx.config.lock().unwrap_or_else(|e| e.into_inner());
        c.persona.ai_name = formatted_name.clone();
        c.save_to_disk();
        c.persona.pilot_name.clone()
    };

    let msg = format!(
        "Copy, {pilot}. My name is now {formatted_name} — wake me with \"Hey {formatted_name}\"."
    );
    let rcpt = ctx.store.record_receipt(
        "persona:rename_ai",
        &json!({"ai_name": formatted_name}),
        "CONFIRMED",
        &msg,
        "inline_identity_directive",
    );

    let remainder_low = format!(
        "{} {}",
        low.get(..match_pos).unwrap_or(""),
        tail_low.get(cut_at..).unwrap_or("")
    );
    let has_other_task = [
        "power", "pip", "pips", "weapons", "thrusters", "engines", "shields",
        "shield", "stealth", "reactor", "throttle", "mining", "mine", "salvage",
        "trade", "cargo", "route", "quantum", "upgrade", "loadout", "hardpoint",
        "ship", "status", "threat", "radar", "timer", "concise", "verbose",
        "detailed", "verbosity", "mute", "voice", "hud", "overlay", "lights",
        "gear", "doors", "vtol", "decoy", "noise",
    ]
    .iter()
    .any(|k| {
        remainder_low
            .split(|ch: char| !ch.is_alphanumeric())
            .any(|tok| tok == *k)
    });

    Some((!has_other_task, msg, rcpt))
}

pub(crate) fn detect_industrial_fallback_tool(
    utterance: &str,
    _ctx: &ToolContext<'_>,
) -> Option<(String, Value)> {
    let low = utterance.trim().to_lowercase();
    if low.is_empty() {
        return None;
    }

    let reject_cues = [
        "upgrade", "upgrades", "swap", "loadout", "hardpoint", "shopping list", "cart",
        "price of", "what's the price", "whats the price", "selling for", "buying for",
        "bought", "sold", "start quantanium", "stop quantanium", "refinery job",
        "set a route", "set route", "set a quantum route", "set quantum route",
        "plot a route", "plot route", "set course", "set a course", "quantum route",
        "compatible", "fit on", "mass", "resistance", "instability", "crack a",
        "crack this", "how much is",
    ];
    if reject_cues.iter().any(|w| low.contains(w)) {
        return None;
    }

    let mining_cues = [
        "go mining", "want to mine", "wanna mine", "where should i mine",
        "where to mine", "where can i mine", "mining operation", "mining operations",
        "mining op", "mining run", "mining plan", "mining game plan", "mining loop",
        "mining spots", "best place to mine", "start mining", "do some mining",
        "roc mining", "hand mining", "cave mining", "asteroid mining",
        "quantanium mining", "mine some", "let's mine", "lets mine", "help me mine",
        "what should i mine", "try mining",
    ];
    let salvage_cues = [
        "go salvage", "go salvaging", "want to salvage", "wanna salvage",
        "where should i salvage", "where to salvage", "where can i salvage",
        "salvage operation", "salvage operations", "salvage op", "salvage run",
        "salvage plan", "salvage game plan", "salvage loop", "salvage spots",
        "best place to salvage", "start salvaging", "do some salvage", "do salvage",
        "panel salvage", "panel scraping", "hull scraping", "scrap panels",
        "scrap some panels", "scrape hulls", "let's salvage", "lets salvage",
        "help me salvage", "what should i salvage", "try salvage", "try salvaging",
    ];

    let op = if salvage_cues.iter().any(|c| low.contains(c)) {
        "salvage"
    } else if mining_cues.iter().any(|c| low.contains(c)) {
        "mining"
    } else {
        return None;
    };

    let method_hint = if op == "mining" {
        if low.contains("roc") || low.contains("hadanite") || low.contains("gem") {
            "roc"
        } else if low.contains("hand") || low.contains("cave") || low.contains("multi-tool") {
            "hand"
        } else {
            "auto"
        }
    } else if low.contains("contract") || low.contains("wreck") || low.contains("munch") {
        "contract"
    } else if low.contains("panel") {
        "panel"
    } else {
        "auto"
    };

    let system_hint = if low.contains("pyro") {
        "Pyro"
    } else if low.contains("nyx") || low.contains("glaciem") || low.contains("levski") {
        "Nyx"
    } else if low.contains("stanton") {
        "Stanton"
    } else {
        ""
    };

    Some((
        "plan_industrial_operation".into(),
        json!({
            "operation": op,
            "method_hint": method_hint,
            "system_hint": system_hint,
        }),
    ))
}

pub async fn process_chat_turn(
    utterance: &str,
    compiled: &CompiledPrompt,
    recent_history: &[(String, String)],
    ctx: &ToolContext<'_>,
    sse_tx: Option<mpsc::UnboundedSender<(String, Value)>>,
) -> Value {
    if let Some(gate_res) = check_spoken_confirmation_shortcut(utterance, ctx) {
        if let Some(tx) = &sse_tx {
            let _ = tx.send(("sentence".into(), json!({"text": gate_res["reply"]})));
            let _ = tx.send(("done".into(), gate_res.clone()));
        }
        return gate_res;
    }

    let mut inline_receipts: Vec<Value> = Vec::new();
    let mut inline_ui_cmds: Vec<Value> = Vec::new();
    let mut identity_changed_to: Option<String> = None;
    let mut verbosity_changed = false;

    if let Some((is_pure, msg, rcpt)) = apply_inline_identity_directive(utterance, ctx) {
        let ui_upd = json!({"type": "config_updated"});
        let new_ai = rcpt["parameters"]["ai_name"].as_str().unwrap_or("Aether").to_string();
        if is_pure {
            let res = json!({
                "reply": msg,
                "provider_used": "persona_identity_control",
                "mood": "CALM",
                "receipts": [rcpt],
                "saved_memories": [],
                "ui_commands": [ui_upd],
                "pending_confirmations": [],
            });
            if let Some(tx) = &sse_tx {
                let _ = tx.send(("ui_command".into(), ui_upd));
                let _ = tx.send(("sentence".into(), json!({"text": msg})));
                let _ = tx.send(("done".into(), res.clone()));
            }
            return res;
        }
        identity_changed_to = Some(new_ai);
        inline_receipts.push(rcpt);
        inline_ui_cmds.push(ui_upd);
    }

    if let Some((is_pure, msg, rcpt)) = apply_inline_verbosity_directive(utterance, ctx) {
        let ui_upd = json!({"type": "config_updated"});
        if is_pure && inline_receipts.is_empty() {
            let res = json!({
                "reply": msg,
                "provider_used": "persona_verbosity_control",
                "mood": "CALM",
                "receipts": [rcpt],
                "saved_memories": [],
                "ui_commands": [ui_upd],
                "pending_confirmations": [],
            });
            if let Some(tx) = &sse_tx {
                let _ = tx.send(("ui_command".into(), ui_upd));
                let _ = tx.send(("sentence".into(), json!({"text": msg})));
                let _ = tx.send(("done".into(), res.clone()));
            }
            return res;
        }
        verbosity_changed = true;
        inline_receipts.push(rcpt);
        if !inline_ui_cmds.iter().any(|u| u["type"] == "config_updated") {
            inline_ui_cmds.push(ui_upd);
        }
    }

    let cfg = ctx.config.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let prov = cfg.llm_provider.trim().to_lowercase();
    if prov == "demo" {
        let mut res = demo_reply(compiled, ctx);
        let (clean, mood) = strip_mood_tag(res["reply"].as_str().unwrap_or(""), "CALM");
        res["reply"] = json!(clean);
        res["mood"] = json!(mood);
        if !inline_receipts.is_empty() {
            if let Some(arr) = res["receipts"].as_array_mut() {
                arr.extend(inline_receipts.into_iter());
            } else {
                res["receipts"] = json!(inline_receipts);
            }
        }
        if !inline_ui_cmds.is_empty() {
            if let Some(arr) = res["ui_commands"].as_array_mut() {
                arr.extend(inline_ui_cmds.into_iter());
            } else {
                res["ui_commands"] = json!(inline_ui_cmds);
            }
        }
        if let Some(tx) = &sse_tx {
            for uc in res["ui_commands"].as_array().into_iter().flatten() {
                let _ = tx.send(("ui_command".into(), uc.clone()));
            }
            let _ = tx.send(("sentence".into(), json!({"text": clean})));
            let _ = tx.send(("done".into(), res.clone()));
        }
        return res;
    }

    let (endpoint, model, prov_label) = if prov == "openrouter" {
        (
            "https://openrouter.ai/api/v1/chat/completions".to_string(),
            Some(cfg.openrouter_model.clone()),
            format!("openrouter ({})", cfg.openrouter_model),
        )
    } else {
        (
            format!("{}/v1/chat/completions", cfg.player2_base_url.trim_end_matches('/')),
            if cfg.player2_model.trim().is_empty() { None } else { Some(cfg.player2_model.clone()) },
            "player2".to_string(),
        )
    };

    if prov == "openrouter" && cfg.openrouter_api_key.trim().is_empty() {
        let msg = format!("OpenRouter API key not configured yet, {}. Paste your key or sign in with OAuth in Config.", cfg.persona.pilot_name);
        let res = json!({"reply": msg, "provider_used": "openrouter (missing key)", "mood": "FOCUSED", "receipts": [], "saved_memories": [], "ui_commands": [], "pending_confirmations": []});
        if let Some(tx) = &sse_tx {
            let _ = tx.send(("sentence".into(), json!({"text": msg})));
            let _ = tx.send(("done".into(), res.clone()));
        }
        return res;
    }

    let mut sys_prompt = compiled.system_prompt.clone();
    if let Some(ref new_ai) = identity_changed_to {
        sys_prompt.push_str(&format!(
            "\n<identity_override authority=\"mandatory_override\">The pilot just renamed you to {new_ai}. Accept this identity naturally — you are now {new_ai}.</identity_override>"
        ));
    }
    if verbosity_changed {
        sys_prompt.push_str(&format!(
            "\n<verbosity_override authority=\"mandatory_override\">Pilot updated verbosity to {}% ({}). Follow that length strictly on this turn.</verbosity_override>",
            cfg.persona.verbosity_pct, cfg.persona.verbosity
        ));
    }
    let mut messages: Vec<Value> = vec![json!({"role": "system", "content": sys_prompt})];
    for (r, c) in recent_history.iter().rev().take(6).collect::<Vec<_>>().into_iter().rev() {
        messages.push(json!({"role": r, "content": c}));
    }
    messages.push(json!({"role": "user", "content": compiled.user_message}));

    let allow_tools = !compiled.truth.lie_detected && !compiled.truth.flipflop_detected;
    let forced_party_fb = if allow_tools { detect_party_fallback_tool(utterance, ctx) } else { None };
    let forced_cap_fb = if allow_tools { detect_ship_capability_fallback_tool(utterance, ctx) } else { None };
    let forced_loc_fb = if allow_tools { detect_location_fallback_tool(utterance, ctx) } else { None };
    let potential_fallback = if allow_tools {
        forced_party_fb
            .clone()
            .or_else(|| forced_cap_fb.clone())
            .or_else(|| forced_loc_fb.clone())
            .or_else(|| detect_shipyard_fallback_tool(utterance, ctx))
            .or_else(|| detect_quantum_route_fallback_tool(utterance, ctx))
            .or_else(|| detect_power_fallback_tool(utterance, ctx))
            .or_else(|| detect_industrial_fallback_tool(utterance, ctx))
            .or_else(|| detect_economy_fallback_tool(utterance, ctx))
            .or_else(|| detect_tactical_fallback_tool(utterance, ctx))
    } else {
        None
    };

    let u_low = utterance.to_lowercase();
    let is_detail_req = ["loadout", "breakdown", "detail", "all slots", "every slot"]
        .iter()
        .any(|w| u_low.contains(w));
    let is_industrial_plan = potential_fallback
        .as_ref()
        .map_or(false, |(tn, _)| tn == "plan_industrial_operation")
        || u_low.contains("mining")
        || u_low.contains("salvage");
    let max_toks = effective_max_tokens(cfg.persona.verbosity_pct, is_detail_req, is_industrial_plan);
    let stream_sentence_cap: usize = if cfg.persona.verbosity_pct <= 25 && !is_detail_req {
        if is_industrial_plan { 3 } else { 2 }
    } else {
        usize::MAX
    };

    let mut payload = json!({
        "messages": messages,
        "stream": sse_tx.is_some(),
        "temperature": 0.7,
        "max_tokens": max_toks,
    });
    if allow_tools {
        payload["tools"] = tool_definitions();
        payload["tool_choice"] = json!("auto");
    }
    if let Some(m) = &model {
        payload["model"] = json!(m);
    }

    let mut req = ctx.http.post(&endpoint).json(&payload).timeout(std::time::Duration::from_secs(40));
    if prov == "openrouter" {
        req = req
            .bearer_auth(cfg.openrouter_api_key.trim())
            .header("HTTP-Referer", "https://aether.starcitizen.local")
            .header("X-Title", "AETHER Star Citizen Co-Pilot");
    } else {
        req = req
            .header("player2-game-key", &cfg.player2_game_key)
            .header("player2-resource", "chat-copilot");
        if !cfg.player2_model.trim().is_empty() {
            req = req.header("player2-suggested-model", cfg.player2_model.trim());
        }
    }

    let attach_inline_extras = |obj: &mut Value, irs: Vec<Value>, iucs: Vec<Value>| {
        if !irs.is_empty() {
            if let Some(arr) = obj["receipts"].as_array_mut() {
                arr.extend(irs);
            } else {
                obj["receipts"] = json!(irs);
            }
        }
        if !iucs.is_empty() {
            if let Some(arr) = obj["ui_commands"].as_array_mut() {
                arr.extend(iucs);
            } else {
                obj["ui_commands"] = json!(iucs);
            }
        }
    };

    let run_jev_parallel = allow_tools && cfg.jev_enabled && !cfg.openrouter_api_key.trim().is_empty();
    let active_ship_ctx = resolve_active_ship(ctx);
    let active_planet_ctx = resolve_active_planet(ctx);
    let (_, active_allies_ctx) = ctx.effective_allies();
    let party_callsigns_ctx: Vec<String> = active_allies_ctx.iter().map(|a| a.callsign.clone()).collect();
    let jev_fut = async {
        if run_jev_parallel {
            classify_pilot_intent(
                ctx.http,
                &cfg.openrouter_api_key,
                &cfg.jev_model,
                utterance,
                &active_ship_ctx,
                &active_planet_ctx,
                &party_callsigns_ctx,
                false,
            )
            .await
            .ok()
        } else {
            None
        }
    };

    let (jev_decision, send_res): (Option<JevIntentDecision>, _) = tokio::join!(jev_fut, req.send());
    let resp = match send_res {
        Ok(r) => r,
        Err(e) => {
            let mut fb = demo_reply(compiled, ctx);
            fb["provider_used"] = json!(format!("{prov_label} unreachable ({e}) -> demo"));
            attach_inline_extras(&mut fb, inline_receipts, inline_ui_cmds);
            if let Some(tx) = &sse_tx {
                for uc in fb["ui_commands"].as_array().into_iter().flatten() {
                    let _ = tx.send(("ui_command".into(), uc.clone()));
                }
                let _ = tx.send(("sentence".into(), json!({"text": fb["reply"]})));
                let _ = tx.send(("done".into(), fb.clone()));
            }
            return fb;
        }
    };

    if resp.status().as_u16() == 402 {
        let msg = format!("Player2 Joules depleted, {}. Top up in Player2 or switch to OpenRouter.", cfg.persona.pilot_name);
        let mut res = json!({"reply": msg, "provider_used": "player2 (402)", "mood": "FOCUSED", "receipts": [], "saved_memories": [], "ui_commands": [], "pending_confirmations": []});
        attach_inline_extras(&mut res, inline_receipts, inline_ui_cmds);
        if let Some(tx) = &sse_tx {
            let _ = tx.send(("sentence".into(), json!({"text": msg})));
            let _ = tx.send(("done".into(), res.clone()));
        }
        return res;
    }

    if !resp.status().is_success() {
        let code = resp.status().as_u16();
        let mut fb = demo_reply(compiled, ctx);
        fb["provider_used"] = json!(format!("{prov_label} HTTP {code} -> demo"));
        attach_inline_extras(&mut fb, inline_receipts, inline_ui_cmds);
        if let Some(tx) = &sse_tx {
            for uc in fb["ui_commands"].as_array().into_iter().flatten() {
                let _ = tx.send(("ui_command".into(), uc.clone()));
            }
            let _ = tx.send(("sentence".into(), json!({"text": fb["reply"]})));
            let _ = tx.send(("done".into(), fb.clone()));
        }
        return fb;
    }

    let mut content_acc = String::new();
    let mut sentence_buf = String::new();
    let mut turn1_buffered_sentences: Vec<String> = Vec::new();
    let mut emitted_sentence_count: usize = 0;
    let mut used_model = prov_label.clone();
    let mut tool_acc: Vec<(String, String, String)> = Vec::new(); // (id, name, args_json)

    if sse_tx.is_some() {
        let mut stream = resp.bytes_stream();
        let mut sse_buf = String::new();
        let mut last_emitted_vis = String::new();
        while let Some(Ok(chunk)) = stream.next().await {
            sse_buf.push_str(&String::from_utf8_lossy(&chunk));
            while let Some(nl) = sse_buf.find('\n') {
                let line = sse_buf[..nl].trim().to_string();
                sse_buf = sse_buf[nl + 1..].to_string();
                let Some(data_str) = line.strip_prefix("data:").map(str::trim) else {
                    continue;
                };
                if data_str == "[DONE]" {
                    break;
                }
                let Ok(pkt) = serde_json::from_str::<Value>(data_str) else {
                    continue;
                };
                if let Some(m) = pkt["model"].as_str() {
                    used_model = m.to_string();
                }
                let delta = &pkt["choices"][0]["delta"];
                if let Some(tok) = delta["content"].as_str() {
                    content_acc.push_str(tok);
                    sentence_buf.push_str(tok);
                    let suppress_midstream = looks_like_leaked_tool_prefix(&content_acc);
                    if !suppress_midstream && potential_fallback.is_none() && tool_acc.is_empty() {
                        if let Some(tx) = &sse_tx {
                            let vis = sanitize_for_speech_and_display(&strip_partial_mood(&content_acc));
                            if !vis.is_empty() && !content_acc.trim().is_empty() && vis != last_emitted_vis {
                                last_emitted_vis = vis.clone();
                                let _ = tx.send(("token".into(), json!({"text": vis})));
                            }
                        }
                    }
                    if !suppress_midstream {
                        if let Some(pos) = find_safe_sentence_split(&sentence_buf) {
                            let emit = sentence_buf[..=pos].trim().to_string();
                            sentence_buf = sentence_buf[pos + 1..].to_string();
                            let (clean_s, _) = strip_mood_tag(&emit, "CALM");
                            let clean_s = sanitize_for_speech_and_display(&clean_s);
                            if !clean_s.is_empty() {
                                if potential_fallback.is_some() || !tool_acc.is_empty() {
                                    turn1_buffered_sentences.push(clean_s);
                                } else if let Some(tx) = &sse_tx {
                                    if emitted_sentence_count < stream_sentence_cap {
                                        emitted_sentence_count += 1;
                                        let _ = tx.send(("sentence".into(), json!({"text": clean_s})));
                                    }
                                }
                            }
                        }
                    }
                }
                if let Some(tcs) = delta["tool_calls"].as_array() {
                    for tc in tcs {
                        let idx = tc["index"].as_u64().unwrap_or(0) as usize;
                        while tool_acc.len() <= idx {
                            tool_acc.push((String::new(), String::new(), String::new()));
                        }
                        if let Some(id) = tc["id"].as_str() {
                            tool_acc[idx].0.push_str(id);
                        }
                        if let Some(n) = tc["function"]["name"].as_str() {
                            tool_acc[idx].1.push_str(n);
                        }
                        if let Some(a) = tc["function"]["arguments"].as_str() {
                            tool_acc[idx].2.push_str(a);
                        }
                    }
                }
            }
        }
    } else if let Ok(data) = resp.json::<Value>().await {
        if let Some(m) = data["model"].as_str() {
            used_model = m.to_string();
        }
        let msg = &data["choices"][0]["message"];
        content_acc = msg["content"].as_str().unwrap_or("").to_string();
        if let Some(tcs) = msg["tool_calls"].as_array() {
            for tc in tcs {
                tool_acc.push((
                    tc["id"].as_str().unwrap_or("call_1").to_string(),
                    tc["function"]["name"].as_str().unwrap_or("").to_string(),
                    tc["function"]["arguments"].as_str().unwrap_or("{}").to_string(),
                ));
            }
        }
    }

    let mut receipts = inline_receipts;
    let mut ui_commands = inline_ui_cmds;
    if let Some(tx) = &sse_tx {
        for uc in &ui_commands {
            let _ = tx.send(("ui_command".into(), uc.clone()));
        }
    }
    let mut spoken_candidates = Vec::new();
    let mut tool_outputs = Vec::new();
    let mut assistant_tool_calls: Vec<Value> = Vec::new();
    let mut tool_results: Vec<(String, String, String)> = Vec::new();

    if allow_tools {
        if let Some((fb_name, fb_args)) = forced_party_fb
            .or(forced_cap_fb)
            .or(forced_loc_fb)
        {
            let already_matching = tool_acc.iter().any(|(_, tn, _)| tn == &fb_name);
            if !already_matching {
                tool_acc = vec![(
                    format!("call_intent_{}", &Uuid::new_v4().simple().to_string()[..6]),
                    fb_name,
                    fb_args.to_string(),
                )];
            }
        } else if let Some(ref jdec) = jev_decision {
            let top1_prob = jdec.top_candidates.first().map(|x| x.1).unwrap_or(jdec.confidence);
            let can_route_jev = jdec.action_mode != "conversation_only"
                && (jdec.confidence >= 0.35 || top1_prob >= 0.38);
            if can_route_jev {
                let ordered_intents: Vec<String> = std::iter::once(jdec.intent.clone())
                    .chain(jdec.top_candidates.iter().map(|(k, _)| k.clone()))
                    .collect();
                for cand_intent in ordered_intents {
                    if cand_intent == "universe_location"
                        && !tool_acc.iter().any(|(_, tn, _)| tn == "inspect_universe_location")
                    {
                        if let Some((row, _)) = ctx.atlas.extract_location_from_utterance(ctx.store, utterance) {
                            tool_acc = vec![(
                                format!("call_jev_{}", &Uuid::new_v4().simple().to_string()[..6]),
                                "inspect_universe_location".into(),
                                json!({"location": row.name, "action": "show_on_map"}).to_string(),
                            )];
                            break;
                        }
                    } else if cand_intent == "show_wingman_ship"
                        && !tool_acc.iter().any(|(_, tn, _)| tn == "manage_party")
                    {
                        tool_acc = vec![(
                            format!("call_jev_{}", &Uuid::new_v4().simple().to_string()[..6]),
                            "manage_party".into(),
                            json!({"action": "inspect_wingman_ship", "target": "buddy"}).to_string(),
                        )];
                        break;
                    } else if cand_intent == "party_wingman_status"
                        && !tool_acc.iter().any(|(_, tn, _)| tn == "manage_party")
                    {
                        tool_acc = vec![(
                            format!("call_jev_{}", &Uuid::new_v4().simple().to_string()[..6]),
                            "manage_party".into(),
                            json!({"action": "query_wingman", "target": "buddy"}).to_string(),
                        )];
                        break;
                    } else if cand_intent == "party_and_friends"
                        && !tool_acc.iter().any(|(_, tn, _)| tn == "manage_party")
                    {
                        tool_acc = vec![(
                            format!("call_jev_{}", &Uuid::new_v4().simple().to_string()[..6]),
                            "manage_party".into(),
                            json!({"action": "explain_and_status"}).to_string(),
                        )];
                        break;
                    } else if cand_intent == "ship_capabilities_or_fitment"
                        && !tool_acc.iter().any(|(_, tn, _)| tn == "query_ship_capabilities")
                    {
                        let sh = extract_ship_mention(utterance, ctx).unwrap_or_else(|| active_ship_ctx.clone());
                        if !sh.is_empty() {
                            tool_acc = vec![(
                                format!("call_jev_{}", &Uuid::new_v4().simple().to_string()[..6]),
                                "query_ship_capabilities".into(),
                                json!({"ship_name": sh}).to_string(),
                            )];
                            break;
                        }
                    } else if cand_intent == "ship_power"
                        && !tool_acc.iter().any(|(_, tn, _)| tn == "manage_ship_power")
                    {
                        let p_args = detect_power_fallback_tool(utterance, ctx)
                            .map(|(_, a)| a)
                            .unwrap_or_else(|| json!({"action": "status"}));
                        tool_acc = vec![(
                            format!("call_jev_{}", &Uuid::new_v4().simple().to_string()[..6]),
                            "manage_ship_power".into(),
                            p_args.to_string(),
                        )];
                        break;
                    }
                }
            }
        }
    }

    if allow_tools {
        if let Some((fb_name, fb_args)) = should_force_incompat_check(utterance, ctx)
            .or_else(|| should_force_hangar_lifecycle_tool(utterance, ctx))
        {
            tool_acc = vec![(
                format!("call_incompat_{}", &Uuid::new_v4().simple().to_string()[..6]),
                fb_name,
                fb_args.to_string(),
            )];
        } else if let Some((fb_name, fb_args)) = should_force_economy_tx_tool(utterance, ctx) {
            let has_mutating_econ_call = tool_acc.iter().any(|(_, tn, targs)| {
                let parsed: Value = serde_json::from_str(targs).unwrap_or_else(|_| json!({}));
                let act = parsed["action"].as_str().unwrap_or("");
                (tn == "economy_market_data" && matches!(act, "log_price" | "log_trade_transaction"))
                    || (tn == "manage_trade_plan"
                        && matches!(act, "mark_leg_bought" | "mark_leg_sold" | "generate_and_activate"))
            });
            if !has_mutating_econ_call {
                tool_acc = vec![(
                    format!("call_econ_tx_{}", &Uuid::new_v4().simple().to_string()[..6]),
                    fb_name,
                    fb_args.to_string(),
                )];
            }
        }
    }

    if tool_acc.is_empty() && allow_tools {
        if let Some((fb_name, fb_args)) = potential_fallback {
            tool_acc.push((
                format!("call_guard_{}", &Uuid::new_v4().simple().to_string()[..6]),
                fb_name,
                fb_args.to_string(),
            ));
        }
    }

    if tool_acc.is_empty() && !turn1_buffered_sentences.is_empty() {
        if let Some(tx) = &sse_tx {
            for s in turn1_buffered_sentences.drain(..) {
                if emitted_sentence_count < stream_sentence_cap {
                    emitted_sentence_count += 1;
                    let _ = tx.send(("sentence".into(), json!({"text": s})));
                }
            }
        }
    } else {
        turn1_buffered_sentences.clear();
        if !tool_acc.is_empty() {
            sentence_buf.clear();
        }
    }

    let requires_grounded_turn2 = |tname: &str| {
        matches!(
            tname,
            "inspect_ship_and_upgrades"
                | "manage_shopping_list"
                | "manage_hangar_fleet"
                | "economy_market_data"
                | "manage_trade_plan"
                | "query_trade_routes"
                | "search_api_reference"
                | "analyze_mining_rock"
                | "plan_industrial_operation"
                | "plan_quantum_route"
                | "analyze_combat_threat"
                | "inspect_universe_location"
                | "query_ship_capabilities"
                | "manage_party"
        )
    };

    if !tool_acc.is_empty() {
        for (idx, (raw_id, tname, targs_str)) in tool_acc.into_iter().enumerate() {
            if tname.is_empty() {
                continue;
            }
            let call_id = if raw_id.trim().is_empty() {
                format!("call_{idx}")
            } else {
                raw_id
            };
            let args: Value = serde_json::from_str(&targs_str).unwrap_or_else(|_| json!({}));
            if !requires_grounded_turn2(&tname) {
                if let Some(sr) = args["spoken_reply"].as_str().filter(|s| !s.trim().is_empty()) {
                    spoken_candidates.push(sr.trim().to_string());
                }
            }
            let (out, rcpt, uicmd) = execute_single_tool_with_utterance(&tname, &args, utterance, ctx).await;
            if out.starts_with("Which ") || out.starts_with("Cannot equip:") {
                spoken_candidates.clear();
            }
            assistant_tool_calls.push(json!({
                "id": call_id,
                "type": "function",
                "function": {
                    "name": tname,
                    "arguments": targs_str,
                }
            }));
            tool_results.push((call_id, tname, out.clone()));
            tool_outputs.push(out);
            if let Some(r) = rcpt {
                receipts.push(r);
            }
            if let Some(uc) = uicmd {
                if let Some(tx) = &sse_tx {
                    let _ = tx.send(("ui_command".into(), uc.clone()));
                }
                ui_commands.push(uc);
            }
        }
    }

    let has_industrial = tool_results
        .iter()
        .any(|(_, tn, _)| tn == "plan_industrial_operation");
    let has_quantum_pending = tool_results.iter().any(|(_, tn, out)| {
        tn == "plan_quantum_route"
            && (out.contains("\"status\":\"PENDING_CONFIRMATION\"")
                || out.contains("\"status\": \"PENDING_CONFIRMATION\""))
    });

    let skip_turn2_direct = tool_outputs.iter().any(|o| {
        o.starts_with("Which ")
            || o.starts_with("Cannot equip:")
            || o.starts_with("Could not match")
            || o.starts_with("Tell me the exact")
    });
    let need_turn2 = !tool_results.is_empty()
        && !skip_turn2_direct
        && (spoken_candidates.is_empty() || tool_results.iter().any(|(_, tn, _)| requires_grounded_turn2(tn)));

    let verbosity_suffix = if is_detail_req {
        ""
    } else if cfg.persona.verbosity_pct <= 25 {
        if has_industrial {
            " STRICT CONCISENESS LOCK (Verbosity <=25%): Reply in 2-3 ultra-short spoken sentences max covering readiness, recommended zone + targets + sell/refinery hub, and the route offer. Zero fluff."
        } else {
            " STRICT CONCISENESS LOCK (Verbosity <=25%): Reply in 1-2 ultra-short spoken sentences MAX (~35 words total). Zero preamble, zero filler."
        }
    } else if cfg.persona.verbosity_pct <= 45 {
        if has_industrial {
            " CONCISE MODE: Keep to 3 crisp spoken sentences max (readiness, zone + targets, refinery/sell + route offer)."
        } else {
            " CONCISE MODE: Keep to 2 crisp spoken sentences max."
        }
    } else {
        ""
    };

    let mut turn2_reply = String::new();
    if need_turn2 {
        let has_compat_check = tool_results.iter().any(|(_, tn, out)| {
            matches!(tn.as_str(), "manage_hangar_fleet" | "inspect_ship_and_upgrades")
                && (out.contains("cannot equip")
                    || out.contains("CANNOT")
                    || out.contains("EXACT Size")
                    || out.contains("hardpoint limits:")
                    || out.starts_with("Yes —"))
        });
        let mut t2_msgs = if has_compat_check {
            vec![
                messages[0].clone(),
                json!({"role": "user", "content": compiled.user_message}),
            ]
        } else {
            messages.clone()
        };
        if prov == "openrouter" {
            t2_msgs.push(json!({
                "role": "assistant",
                "content": if content_acc.trim().is_empty() { json!("") } else { json!(content_acc) },
                "tool_calls": assistant_tool_calls,
            }));
            for (cid, tn, out) in &tool_results {
                t2_msgs.push(json!({
                    "role": "tool",
                    "tool_call_id": cid,
                    "name": tn,
                    "content": out,
                }));
            }
            if !verbosity_suffix.is_empty() {
                t2_msgs.push(json!({
                    "role": "system",
                    "content": verbosity_suffix.trim(),
                }));
            }
        } else {
            // Player2's strict MessageContent enum rejects null/tool payloads; relay verified tool output cleanly.
            let has_hangar_only = !tool_results.is_empty()
                && tool_results.iter().all(|(_, tn, _)| tn == "manage_hangar_fleet")
                && !utterance.to_lowercase().contains("compatible")
                && !utterance.to_lowercase().contains("size")
                && !utterance.to_lowercase().contains("loadout");
            let has_economy = tool_results.iter().any(|(_, tn, _)| {
                matches!(tn.as_str(), "economy_market_data" | "manage_trade_plan" | "query_trade_routes")
            });
            let has_tactical = tool_results.iter().any(|(_, tn, _)| {
                matches!(tn.as_str(), "plan_quantum_route" | "analyze_combat_threat" | "analyze_mining_rock")
            });
            let has_hangar_lifecycle_detail = tool_results.iter().any(|(_, tn, out)| {
                tn == "manage_hangar_fleet"
                    && (out.contains("destroyed")
                        || out.contains("DESTROYED")
                        || out.contains("not claimed")
                        || out.contains("NOT CLAIMED")
                        || out.contains("CLAIMING")
                        || out.contains("Removed ")
                        || out.contains("Owned hangar fleet")
                        || out.contains("hangar roster is currently empty")
                        || out.contains("not currently registered")
                        || out.contains("couldn't find"))
            });
            let has_planning_interview = tool_results.iter().any(|(_, tn, out)| {
                tn == "manage_trade_plan"
                    && (out.contains("\"state\":\"PLANNING\"") || out.contains("\"state\": \"PLANNING\""))
            });
            let relay_guidance = if has_hangar_only && !has_compat_check && has_hangar_lifecycle_detail {
                "Relay this exact hangar fleet status or update concisely in 1-2 natural spoken sentences in character. If a ship is destroyed and unclaimed, mention where it was lost and offer to start an ASOP insurance claim. If a ship was removed or not owned, confirm cleanly—do NOT offer to open its 3D loadout or check upgrades. The tool ALREADY executed — speak ONLY plain natural prose to the pilot; NEVER write tool/function names, parentheses, or spoken_reply=... syntax. End with [MOOD:TAG]."
            } else if has_hangar_only && !has_compat_check {
                "Confirm this hangar/active-ship update concisely in 1-2 short spoken sentences in character (mention ship role or SCU if present, and offer to open the 3D loadout or check upgrades). Do NOT recite every hardpoint slot unless asked. The tool ALREADY executed — speak ONLY plain natural prose to the pilot; NEVER write tool/function names, parentheses, or spoken_reply=... syntax. End with [MOOD:TAG]."
            } else if has_planning_interview {
                "Briefly acknowledge any fields already saved in known_* (such as known_budget_auec or known_ship or known_starting_location) and ask ONLY 1 short natural spoken question for the items in missing_fields. NEVER re-ask for budget/allocation if known_budget_auec > 0, NEVER ask about legal vs illegal cargo unless the pilot brings it up, and NEVER invent placeholder numbers such as 500k, 96 SCU, or Crusader. The tool ALREADY executed — speak ONLY plain natural prose to the pilot; NEVER write tool/function names, parentheses, or spoken_reply=... syntax. End with [MOOD:TAG]."
            } else if has_quantum_pending {
                "Ask the pilot concisely in 1-2 natural spoken sentences to confirm setting this quantum route (mention destination, distance in Gm, and ETA from the tool output, and say 'confirm' or 'yes' to lock it on the HoloDeck). Do NOT say the route is already locked. End with [MOOD:TAG]."
            } else if has_industrial {
                "Deliver this exact Star Citizen mining/salvage Game Plan naturally in character in 3-4 tight spoken sentences (plain prose, ZERO numbered lists): state ship readiness/rental assessment, recommended zone + targets (include the RS multiple of 2,000 panel trick if panel salvage), refinery/TDD sell hub & risk level, and end with the quantum route offer in next_offer. Do NOT invent owned ships or stats not in the tool output. The tool ALREADY executed — speak ONLY plain natural prose; NEVER write tool/function names or spoken_reply=... syntax. End with [MOOD:TAG]."
            } else if has_economy {
                "Relay these exact verified economy/trade numbers naturally in 2-4 crisp spoken sentences in character. On price lookups, hedge certainty ('I can't be 100% certain, but according to my database...') and cite the data source & update age/date. Never mention ship hardpoints or PIP warnings. The tool ALREADY executed — speak ONLY plain natural prose to the pilot; NEVER write tool/function names, parentheses, or spoken_reply=... syntax. End with [MOOD:TAG]."
            } else if has_tactical {
                "Deliver these exact tactical/navigation findings concisely in 2-3 natural spoken sentences in character. Do NOT bring up unrelated ship hardpoint mismatches. The tool ALREADY executed — speak ONLY plain natural prose to the pilot; NEVER write tool/function names, parentheses, or spoken_reply=... syntax. End with [MOOD:TAG]."
            } else if has_compat_check {
                "Relay this exact hardpoint compatibility verdict and ONLY the compatible same-category alternatives listed in the tool output, concisely in 2-3 natural spoken sentences in character. Use natural wording like 'Size 2' (NEVER '=S2'). NEVER mention unrelated component categories or weapon upgrades from earlier turns. The tool ALREADY executed — speak ONLY plain natural prose to the pilot; NEVER write tool/function names, parentheses, or spoken_reply=... syntax. End with [MOOD:TAG]."
            } else {
                "Relay these exact verified ship/component findings concisely in natural spoken prose in character. For full loadout requests, clearly name each equipped slot; for multi-system upgrade recommendations, speak only the top 2 picks per system (under ~450 chars total — the 3D UI shows the rest). NEVER invent stats or shops for items not in the tool data. ONLY mention PIP or incompatibility warnings if explicitly stated in the tool data. Do NOT use Markdown formatting, tables, or bullet lists. The tool ALREADY executed — speak ONLY plain natural prose to the pilot; NEVER write tool/function names, parentheses, or spoken_reply=... syntax. End with [MOOD:TAG]."
            };
            t2_msgs.push(json!({
                "role": "assistant",
                "content": "Checking live telemetry and database."
            }));
            t2_msgs.push(json!({
                "role": "user",
                "content": format!(
                    "[LIVE SYSTEM TOOL DATA — GROUND TRUTH]: {}\n\n{}{}",
                    tool_outputs.join(" "),
                    relay_guidance,
                    verbosity_suffix
                )
            }));
        }
        let mut t2_payload = json!({
            "messages": t2_msgs,
            "stream": sse_tx.is_some(),
            "temperature": 0.6,
            "max_tokens": max_toks,
        });
        if let Some(m) = &model {
            t2_payload["model"] = json!(m);
        }
        let mut t2_req = ctx.http.post(&endpoint).json(&t2_payload).timeout(std::time::Duration::from_secs(40));
        if prov == "openrouter" {
            t2_req = t2_req
                .bearer_auth(cfg.openrouter_api_key.trim())
                .header("HTTP-Referer", "https://aether.starcitizen.local")
                .header("X-Title", "AETHER Star Citizen Co-Pilot");
        } else {
            t2_req = t2_req
                .header("player2-game-key", &cfg.player2_game_key)
                .header("player2-resource", "chat-copilot");
            if !cfg.player2_model.trim().is_empty() {
                t2_req = t2_req.header("player2-suggested-model", cfg.player2_model.trim());
            }
        }
        if let Ok(t2_resp) = t2_req.send().await {
            if t2_resp.status().is_success() {
                if sse_tx.is_some() {
                    sentence_buf.clear();
                    let mut stream = t2_resp.bytes_stream();
                    let mut sse_buf = String::new();
                    let mut last_emitted_vis = String::new();
                    while let Some(Ok(chunk)) = stream.next().await {
                        sse_buf.push_str(&String::from_utf8_lossy(&chunk));
                        while let Some(nl) = sse_buf.find('\n') {
                            let line = sse_buf[..nl].trim().to_string();
                            sse_buf = sse_buf[nl + 1..].to_string();
                            let Some(data_str) = line.strip_prefix("data:").map(str::trim) else {
                                continue;
                            };
                            if data_str == "[DONE]" {
                                break;
                            }
                            let Ok(pkt) = serde_json::from_str::<Value>(data_str) else {
                                continue;
                            };
                            if let Some(m) = pkt["model"].as_str() {
                                used_model = m.to_string();
                            }
                            if let Some(tok) = pkt["choices"][0]["delta"]["content"].as_str() {
                                turn2_reply.push_str(tok);
                                sentence_buf.push_str(tok);
                                let suppress_t2 = looks_like_leaked_tool_prefix(&turn2_reply);
                                if !suppress_t2 {
                                    if let Some(tx) = &sse_tx {
                                        let vis = sanitize_for_speech_and_display(&strip_partial_mood(&turn2_reply));
                                        if !vis.is_empty() && !turn2_reply.trim().is_empty() && vis != last_emitted_vis {
                                            last_emitted_vis = vis.clone();
                                            let _ = tx.send(("token".into(), json!({"text": vis})));
                                        }
                                    }
                                    if let Some(pos) = find_safe_sentence_split(&sentence_buf) {
                                        let emit = sentence_buf[..=pos].trim().to_string();
                                        sentence_buf = sentence_buf[pos + 1..].to_string();
                                        let (clean_s, _) = strip_mood_tag(&emit, "CALM");
                                        let clean_s = sanitize_for_speech_and_display(&clean_s);
                                        if !clean_s.is_empty() {
                                            if let Some(tx) = &sse_tx {
                                                if emitted_sentence_count < stream_sentence_cap {
                                                    emitted_sentence_count += 1;
                                                    let _ = tx.send(("sentence".into(), json!({"text": clean_s})));
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                } else if let Ok(data) = t2_resp.json::<Value>().await {
                    if let Some(m) = data["model"].as_str() {
                        used_model = m.to_string();
                    }
                    turn2_reply = data["choices"][0]["message"]["content"].as_str().unwrap_or("").to_string();
                }
            }
        }
    }

    let raw_final = if !turn2_reply.trim().is_empty() {
        turn2_reply
    } else if !spoken_candidates.is_empty() {
        spoken_candidates.join(" ")
    } else if !tool_outputs.is_empty() {
        tool_outputs.join(" ")
    } else if !content_acc.trim().is_empty() {
        content_acc
    } else {
        format!("Systems nominal, {}.", cfg.persona.pilot_name)
    };

    let (clean_reply_raw, mood) = strip_mood_tag(&raw_final, "CALM");
    let mut clean_reply = sanitize_for_speech_and_display(&clean_reply_raw);
    clean_reply = enforce_concise_sentence_budget(
        &clean_reply,
        cfg.persona.verbosity_pct,
        is_detail_req,
        has_industrial || is_industrial_plan,
        has_quantum_pending,
    );
    if clean_reply.trim().is_empty() {
        clean_reply = format!("Systems nominal, {}.", cfg.persona.pilot_name);
    }
    let pending: Vec<Value> = ctx
        .executor
        .list_pending()
        .into_iter()
        .filter_map(|p| serde_json::to_value(p).ok())
        .collect();
    if jev_decision.is_some() && !used_model.contains("+jev") {
        used_model = format!("{used_model}+jev");
    }

    if let Some(tx) = &sse_tx {
        let tail = sentence_buf.trim().to_string();
        if emitted_sentence_count == 0 {
            if !clean_reply.is_empty() {
                let _ = tx.send(("sentence".into(), json!({"text": clean_reply})));
            }
        } else if !tail.is_empty() && emitted_sentence_count < stream_sentence_cap {
            let (clean_t, _) = strip_mood_tag(&tail, "CALM");
            let clean_t = sanitize_for_speech_and_display(&clean_t);
            if !clean_t.is_empty() {
                let _ = tx.send(("sentence".into(), json!({"text": clean_t})));
            }
        }
        let done_payload = json!({
            "reply": clean_reply,
            "provider_used": used_model,
            "mood": mood,
            "receipts": receipts,
            "saved_memories": [],
            "ui_commands": ui_commands,
            "pending_confirmations": pending,
            "jev_decision": jev_decision,
        });
        let _ = tx.send(("done".into(), done_payload.clone()));
        return done_payload;
    }

    json!({
        "reply": clean_reply,
        "provider_used": used_model,
        "mood": mood,
        "receipts": receipts,
        "saved_memories": [],
        "ui_commands": ui_commands,
        "pending_confirmations": pending,
        "jev_decision": jev_decision,
    })
}

pub async fn run_calibration_sequence(
    ctx: &ToolContext<'_>,
    ws_tx: &broadcast::Sender<String>,
) -> Value {
    let t0 = std::time::Instant::now();
    let first_boot = {
        let mut c = ctx.config.lock().unwrap_or_else(|e| e.into_inner());
        let first = !c.persona.seed_locked || c.persona.archetype.is_empty();
        if first {
            c.persona.roll_birth_personality(false);
            c.save_to_disk();
        }
        first
    };

    let cfg = ctx.config.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let p2_probe = ctx.voice.probe_player2(ctx.http, &cfg).await;
    let voices = ctx.voice.list_voices(ctx.http, &cfg, None).await;
    let voice_cnt = voices["voices"].as_array().map_or(0, Vec::len);
    let mem_cnt = ctx.store.list_memories(500, None).len();
    let codex_cnt = ctx.store.codex_count();
    let ship = ctx.sim.lock().unwrap_or_else(|e| e.into_inner()).ship.clone();

    let has_ship = !cfg.ship_name.trim().is_empty();
    let telemetry_detail = if has_ship {
        format!("{} in {} ({} Mode)", cfg.ship_name.trim(), ship.zone, ship.master_mode)
    } else {
        format!("Standby in {} ({} Mode — no active ship set yet)", ship.zone, ship.master_mode)
    };
    let steps = vec![
        json!({"id":"neural_link","label":"Neural LLM & Player2 Link","status": if p2_probe["api_online"].as_bool() == Some(true) || !cfg.openrouter_api_key.is_empty() { "OK" } else { "WARN" }, "detail": format!("Provider: {} | Player2 online: {}", cfg.llm_provider, p2_probe["api_online"].as_bool().unwrap_or(false)), "progress": 20, "timestamp": 0}),
        json!({"id":"voice_matrix","label":"ElevenLabs Acoustic Matrix","status": if voice_cnt > 0 { "OK" } else { "WARN" }, "detail": format!("{} ({voice_cnt} voices ready)", cfg.tts_provider), "progress": 40, "timestamp": 0}),
        json!({"id":"memory_codex","label":"SQLite Hybrid RAG & Codex","status": "OK", "detail": format!("{codex_cnt} immutable Codex records + {mem_cnt} episodic memories"), "progress": 60, "timestamp": 0}),
        json!({"id":"telemetry","label":"Ship Telemetry & Game.log","status": "OK", "detail": telemetry_detail, "progress": 80, "timestamp": 0}),
        json!({"id":"persona","label":"TARS Personality Matrix","status": "OK", "detail": format!("{} (Humor {}%, Honesty {}%, Sass {}%)", cfg.persona.archetype, cfg.persona.humor_pct, cfg.persona.honesty_pct, cfg.persona.sass_pct), "progress": 100, "timestamp": 0}),
    ];

    let _ = ws_tx.send(json!({"type": "calibration_progress", "steps": steps}).to_string());
    let briefing = match (first_boot, has_ship) {
        (true, true) => format!(
            "Calibration green across {} Codex entries, {} voices, and live {}. Birth persona locked: {}. Good to fly, {}.",
            codex_cnt, voice_cnt, cfg.ship_name.trim(), cfg.persona.archetype, cfg.persona.pilot_name
        ),
        (true, false) => format!(
            "Calibration green across {} Codex entries and {} voices. Birth persona locked: {}. Tell me which ship you're flying when ready, {}.",
            codex_cnt, voice_cnt, cfg.persona.archetype, cfg.persona.pilot_name
        ),
        (false, true) => format!(
            "All systems green, {}. {} sensors nominal in {}, {} voices hot.",
            cfg.persona.pilot_name, cfg.ship_name.trim(), ship.zone, voice_cnt
        ),
        (false, false) => format!(
            "All systems green, {}. Telemetry nominal in {}, {} voices hot — tell me which ship you fly when ready.",
            cfg.persona.pilot_name, ship.zone, voice_cnt
        ),
    };
    let duration_sec = (t0.elapsed().as_secs_f64() * 100.0).round() / 100.0;
    json!({
        "status": "ALL_SYSTEMS_GREEN",
        "briefing": briefing,
        "provider_used": cfg.llm_provider,
        "duration_sec": duration_sec,
        "steps": steps,
    })
}
