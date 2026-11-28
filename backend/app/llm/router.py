"""Unified Decision Authority Router: Strict Player2 API <-> OpenRouter <-> Offline Demo.

Includes live per-provider model catalogs and Person-to-AI Personality Interview synthesis.
"""

from __future__ import annotations

from collections.abc import AsyncGenerator, Awaitable, Callable
from datetime import datetime, timezone
import json
import random
import re
from typing import Any

import httpx

from ..config import AetherConfig, PersonaProfile, VALID_ORB_STYLES
from ..integrations.spotify import SpotifyConnector
from ..integrations.uex import UexTradeAdvisor
from ..rag.compiler import CompiledPrompt
from ..rag.store import MemoryStore
from ..telemetry.actions import ActionExecutor
from ..telemetry.sandbox_ops import (
    FixerSandboxManager,
    QuantumBridgeRadio,
    calculate_crew_payout_split,
    execute_cockpit_macro,
)
from ..telemetry.tactical import analyze_combat_threat, analyze_mining_rock, plan_quantum_route
from ..telemetry.timers import QuantaniumTimerManager, calculate_klescher_parole
from ..voice.tts import VoiceEngine
from .catalog import ALL_KNOWN_TAGS, OpenRouterCatalogAndAuth, classify_openrouter_model

JOKES = [
    "Why did the Drake Corsair pilot bring duct tape to Orison? Because structural integrity is more of a suggestion than a feature.",
    "What's the deadliest boss fight in Stanton? A Grim HEX elevator right after you've loaded 400 SCU of refined Quantanium.",
    "A Vanduul Scythe, a pirate Cutlass, and an Origin 890 Jump walk into a hangar. Only the 890 Jump asks for champagne before exploding.",
    "Why do Star Citizen pilots love Master Modes? Because nothing says 'relaxing road trip' like turning off your shields at 1,100 meters per second.",
]

CURATED_OPENROUTER_MODELS = [
    {"id": "anthropic/claude-3.7-sonnet", "name": "Claude 3.7 Sonnet", "detail": "Anthropic"},
    {"id": "anthropic/claude-3.5-haiku", "name": "Claude 3.5 Haiku", "detail": "Fast / Low-Latency"},
    {"id": "google/gemini-2.5-pro", "name": "Gemini 2.5 Pro", "detail": "Google"},
    {"id": "google/gemini-2.5-flash", "name": "Gemini 2.5 Flash", "detail": "Fast / Low-Latency"},
    {"id": "openai/gpt-4o", "name": "GPT-4o", "detail": "OpenAI"},
    {"id": "openai/gpt-4o-mini", "name": "GPT-4o Mini", "detail": "Fast / Budget"},
    {"id": "deepseek/deepseek-chat-v3-0324", "name": "DeepSeek V3", "detail": "DeepSeek"},
    {"id": "meta-llama/llama-3.3-70b-instruct", "name": "Llama 3.3 70B", "detail": "Meta"},
]

_SPOKEN_REPLY_PROP = {
    "type": "string",
    "description": "Concise, natural in-character spoken confirmation (1 short sentence) to say to the pilot right after this tool succeeds, enabling instant single-turn response.",
}

TOOL_DEFINITIONS: list[dict[str, Any]] = [
    {
        "type": "function",
        "function": {
            "name": "trigger_game_action",
            "description": "Execute a validated Star Citizen ship, engineering power-triangle, countermeasure, combat, or industrial action via TriggerGameActions (and foreground keybind bridge when enabled).",
            "parameters": {
                "type": "object",
                "properties": {
                    "action_id": {
                        "type": "string",
                        "description": "Action ID from the available actions list: toggle_landing_gear, set_master_mode_scm, set_master_mode_nav, toggle_lights, toggle_vtol, toggle_doors, request_landing, spool_quantum, toggle_cruise_control, power_focus_shields, power_focus_weapons, power_focus_thrusters, power_reset_focus, launch_decoy, launch_noise, equalize_shields, target_nearest_hostile, cycle_gimbal_mode, toggle_mining_mode, radar_ping, eject, self_destruct.",
                    },
                    "spoken_reply": _SPOKEN_REPLY_PROP,
                },
                "required": ["action_id"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "save_memory",
            "description": "Save a durable memory in SQLite. IMPORTANT: Use domain='personality' (NOT control_settings!) whenever the pilot tells you HOW to talk, behave, phrase alerts, speak plainly without statistics, question orders, or evolve your personality — personality memories inject directly into your core prompt permanently!",
            "parameters": {
                "type": "object",
                "properties": {
                    "content": {"type": "string", "description": "Natural prose statement of the personality trait, rule, fact, or memory."},
                    "domain": {
                        "type": "string",
                        "enum": ["personality", "episodic", "fleet", "preference", "lore"],
                        "description": "'personality' for how you speak/behave/warn/interact (goes straight into your core prompt); 'episodic'/'fleet'/'preference'/'lore' for crew & world memories.",
                    },
                    "spoken_reply": _SPOKEN_REPLY_PROP,
                },
                "required": ["content"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "spotify_control",
            "description": "Launch Spotify and play a requested song, artist, album, or playlist, or control playback (pause, resume, next, previous, volume, now_playing).",
            "parameters": {
                "type": "object",
                "properties": {
                    "command": {
                        "type": "string",
                        "enum": ["play", "pause", "resume", "next", "previous", "volume", "launch", "now_playing"],
                        "description": "Spotify playback or launch action.",
                    },
                    "query": {
                        "type": "string",
                        "description": "Song name, artist, album, or playlist to search & play (used with command='play').",
                    },
                    "media_type": {
                        "type": "string",
                        "enum": ["track", "playlist", "album", "artist"],
                        "description": "Type of Spotify item to search (default 'track').",
                    },
                    "volume_pct": {
                        "type": "integer",
                        "description": "Target volume percentage 0-100 (used with command='volume').",
                    },
                    "spoken_reply": _SPOKEN_REPLY_PROP,
                },
                "required": ["command"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "change_voice",
            "description": "Change AETHER's live ElevenLabs / Player2 speaking voice on the fly. Use whenever the pilot asks for a specific voice/accent/gender ('British man', 'female narrator', 'Australian', a voice name) OR asks 'what do you want to sound like?' (pass query='choose_for_myself'). The very next spoken reply immediately uses the newly chosen voice!",
            "parameters": {
                "type": "object",
                "properties": {
                    "query": {
                        "type": "string",
                        "description": "Requested voice style, accent, gender, name (e.g. 'British man', 'warm female', 'Adam'), or 'choose_for_myself' to autonomously pick a voice.",
                    },
                    "tts_provider": {
                        "type": "string",
                        "enum": ["player2_elevenlabs", "elevenlabs_direct"],
                        "description": "Optional voice source override. Only pass if the user explicitly asks to switch between Player2 voices and their own ElevenLabs account.",
                    },
                    "spoken_reply": _SPOKEN_REPLY_PROP,
                },
                "required": ["query"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "control_hologram",
            "description": "Control AETHER's multi-system Star Citizen 3D Holographic Map & Camera (Stanton, Pyro, and Nyx!). focus_self, focus_ally, focus_planet, switch_system, and focus_corpse AUTOMATICALLY open the hologram AND fly/zoom in a SINGLE call!",
            "parameters": {
                "type": "object",
                "properties": {
                    "action": {
                        "type": "string",
                        "enum": [
                            "open",
                            "close",
                            "focus_self",
                            "focus_ally",
                            "focus_planet",
                            "switch_system",
                            "focus_corpse",
                            "zoom_in",
                            "zoom_out",
                            "reset_view",
                            "set_view_mode",
                        ],
                        "description": "Hologram view or camera command.",
                    },
                    "target": {
                        "type": "string",
                        "description": "Ally callsign/ship (for focus_ally), star system ('Stanton', 'Pyro', 'Nyx' for switch_system), or any Stanton/Pyro/Nyx planet, moon, or station (e.g. 'Crusader', 'Bloom', 'Monox', 'Terminus', 'Pyro V', 'Delamar', 'Levski').",
                    },
                    "steps": {
                        "type": "integer",
                        "description": "Zoom steps (1 for normal zoom in/out, 2 for 'zoom out more', 3 for full pullback). Default 1.",
                    },
                    "view_mode": {
                        "type": "string",
                        "enum": ["fleet", "ship"],
                        "description": "For set_view_mode: 'fleet' (3D Star System & Friends Holo-Map) or 'ship' (Own-Ship 3D Wireframe).",
                    },
                    "spoken_reply": _SPOKEN_REPLY_PROP,
                },
                "required": ["action"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "control_settings",
            "description": "Open/close AETHER's Settings modal, navigate to any tab (config, persona, systems, rag, receipts), and safely write settings by voice so the pilot never has to click. Protected credentials (API keys, Player2 Mod ID/URL, OAuth tokens) and StarCitizen.exe path are safeguarded and cannot be modified.",
            "parameters": {
                "type": "object",
                "properties": {
                    "ui_action": {
                        "type": "string",
                        "enum": [
                            "open_settings",
                            "close_settings",
                            "switch_tab",
                            "start_calibration",
                            "open_personality_interview",
                            "none",
                        ],
                        "description": "Optional UI navigation command.",
                    },
                    "tab": {
                        "type": "string",
                        "enum": ["config", "persona", "tactical", "systems", "rag", "receipts", "api"],
                        "description": "Target tab inside Settings modal ('tactical' opens Quantum/Mining/Combat & Logbook; 'api' opens API Reference).",
                    },
                    "updates": {
                        "type": "object",
                        "description": "Safe key-value settings to update. Allowed keys: ai_name, pilot_name, tone, verbosity, question_style, humor_style, custom_rules, persona_summary, pilot_callsign, ship_name, wake_word_enabled, proactive_alerts_enabled, tts_enabled, tts_provider, elevenlabs_model_id, llm_provider, player2_model, openrouter_model, telemetry_mode.",
                    },
                    "spoken_reply": _SPOKEN_REPLY_PROP,
                },
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "set_clock",
            "description": "Configure AETHER's own internal clock (sync to 'system' local OS time, 'utc' / Greenwich Zulu time, a UTC offset in hours, or set a custom HH:MM time). SAFEGUARD: Only changes AETHER's internal clock — cannot modify Windows OS system time!",
            "parameters": {
                "type": "object",
                "properties": {
                    "mode": {
                        "type": "string",
                        "enum": ["system", "utc", "offset"],
                        "description": "'system' for local OS time, 'utc' for Greenwich/Zulu UTC+0, 'offset' for custom UTC offset or set_time_hhmm.",
                    },
                    "utc_offset_hours": {
                        "type": "number",
                        "description": "Hours offset from UTC (e.g., -5 for EST, 0 for UTC, 2 for UTC+2). Used when mode='offset'.",
                    },
                    "set_time_hhmm": {
                        "type": "string",
                        "description": "Optional 24h time like '14:30' to align AETHER's internal clock to that exact hour/minute relative to UTC.",
                    },
                    "target_windows_os": {
                        "type": "boolean",
                        "description": "Set true ONLY if the pilot explicitly tried to make you change their Windows computer's OS system clock (triggers polite refusal safeguard).",
                    },
                    "spoken_reply": _SPOKEN_REPLY_PROP,
                },
                "required": ["mode"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "set_personality_sliders",
            "description": "TARS-style live personality parameter control (0-100%): adjust humor_pct, honesty_pct, sass_pct, skepticism_pct, verbosity_pct, or loyalty_pct, OR set reroll_random=true ONLY when the pilot explicitly asks to roll a brand-new random personality.",
            "parameters": {
                "type": "object",
                "properties": {
                    "humor_pct": {"type": "integer", "minimum": 0, "maximum": 100},
                    "honesty_pct": {"type": "integer", "minimum": 0, "maximum": 100},
                    "sass_pct": {"type": "integer", "minimum": 0, "maximum": 100},
                    "skepticism_pct": {"type": "integer", "minimum": 0, "maximum": 100},
                    "verbosity_pct": {"type": "integer", "minimum": 0, "maximum": 100},
                    "loyalty_pct": {"type": "integer", "minimum": 0, "maximum": 100},
                    "reroll_random": {
                        "type": "boolean",
                        "description": "Set true ONLY if the pilot explicitly asks you to generate/reroll a brand new random personality.",
                    },
                    "spoken_reply": _SPOKEN_REPLY_PROP,
                },
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "manage_timers",
            "description": "Start/stop the 15-minute volatile Quantanium cargo countdown OR log/list Star Citizen refinery jobs tied to AETHER's internal clock.",
            "parameters": {
                "type": "object",
                "properties": {
                    "action": {
                        "type": "string",
                        "enum": ["start_quantanium", "stop_quantanium", "add_refinery_job", "list"],
                    },
                    "scu": {"type": "number", "description": "SCU quantity (default 32)."},
                    "station": {"type": "string", "description": "Refinery station (e.g. 'CRU-L1', 'ARC-L1')."},
                    "ore_name": {"type": "string", "description": "Ore being refined (e.g. 'Quantanium', 'Bexalite')."},
                    "method": {"type": "string", "description": "Refining method (e.g. 'Dinyx Solventation', 'Ferron Exchange')."},
                    "duration_minutes": {"type": "number", "description": "Refining duration in minutes (e.g. 60, 720)."},
                    "spoken_reply": _SPOKEN_REPLY_PROP,
                },
                "required": ["action"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "query_trade_routes",
            "description": "Calculate top Star Citizen cargo trade routes & live UEX commodity margins for a given SCU capacity and aUEC budget.",
            "parameters": {
                "type": "object",
                "properties": {
                    "cargo_scu": {"type": "integer", "description": "Ship cargo grid capacity in SCU (e.g. 32, 96, 128, 174, 696)."},
                    "budget_auec": {"type": "integer", "description": "Available aUEC investment capital (e.g. 500000)."},
                    "commodity_filter": {"type": "string", "description": "Optional commodity or location keyword."},
                    "include_high_risk": {"type": "boolean", "description": "Whether to include PvP/Pyro high-risk routes."},
                },
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "propose_model_switch",
            "description": "Search the tagged OpenRouter / Player2 LLM catalog by capability, speed, or model name (e.g. 'faster model', 'claude haiku', 'gemini flash', 'best reasoning model', 'free roleplay model') and queue a SYSTEM-ENFORCED confirmation prompt. Never switches automatically without pilot confirmation!",
            "parameters": {
                "type": "object",
                "properties": {
                    "query": {
                        "type": "string",
                        "description": "Model name, family, or natural-language requirement (e.g. 'faster model', 'gemini 2.5 flash', 'claude sonnet', 'deepseek').",
                    },
                    "desired_tags": {
                        "type": "array",
                        "items": {
                            "type": "string",
                            "enum": list(ALL_KNOWN_TAGS),
                        },
                        "description": "Capability/speed/cost tags to prioritize (e.g. ['ultra-fast', 'tool-calling', 'voice-copilot']).",
                    },
                    "provider": {
                        "type": "string",
                        "enum": ["openrouter", "player2"],
                        "description": "Target LLM provider (defaults to 'openrouter').",
                    },
                    "reason": {
                        "type": "string",
                        "description": "Short 1-phrase reason why this model matches what the pilot asked for.",
                    },
                },
                "required": ["query"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "plan_quantum_route",
            "description": "Plot a Star Citizen Quantum travel route across Stanton, Pyro, and Nyx (including Jump Point Gateways!), calculate Gigameter distance, ETA, and Quantum Fuel required vs your live tank, and automatically draw the 3D Quantum Route Vector on the Holographic Map!",
            "parameters": {
                "type": "object",
                "properties": {
                    "origin": {
                        "type": "string",
                        "description": "Starting planet, moon, or station (e.g. 'Orison', 'Crusader', 'Hurston', 'MicroTech', 'Checkmate'). Defaults to current ship location.",
                    },
                    "destination": {
                        "type": "string",
                        "description": "Target planet, moon, or station across Stanton, Pyro, or Nyx (e.g. 'Bloom', 'Terminus', 'Ruin Station', 'Checkmate', 'Area18', 'Levski').",
                    },
                    "drive_size": {
                        "type": "string",
                        "enum": ["S1", "S2", "S3"],
                        "description": "Quantum Drive size class: 'S1' (fighter), 'S2' (medium/Cutlass/Zeus/MOLE), or 'S3' (large/Galaxy/C2/Polaris).",
                    },
                },
                "required": ["destination"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "analyze_mining_rock",
            "description": "Calculate Star Citizen mining rock fracture feasibility (Solo Prospector vs ARGO MOLE), laser/module/Sabir-gadget setup, and refined SCU aUEC payout for a scanned asteroid or boulder.",
            "parameters": {
                "type": "object",
                "properties": {
                    "ore_name": {"type": "string", "description": "Primary ore (e.g. 'Quantanium', 'Bexalite', 'Taranite', 'Gold', 'Beryl')."},
                    "mass": {"type": "number", "description": "Rock mass (e.g. 6800, 9000, 15000)."},
                    "resistance_pct": {"type": "number", "description": "Rock resistance percentage 0-90 (e.g. 35, 45)."},
                    "instability": {"type": "number", "description": "Rock instability rating (e.g. 6.4)."},
                    "composition_pct": {"type": "number", "description": "Target ore composition percentage 1-100 (default 28)."},
                    "ship_type": {"type": "string", "description": "'Prospector' or 'MOLE'."},
                },
                "required": ["mass"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "analyze_combat_threat",
            "description": "Get an instant Star Citizen combat matchup briefing against a specific enemy ship hull (shield profile, blindspots, SCM turn-fight vs decoupled kite, and decoy/noise countermeasure discipline).",
            "parameters": {
                "type": "object",
                "properties": {
                    "enemy_ship": {
                        "type": "string",
                        "description": "Hostile ship name (e.g. 'Gladius', 'F7A Hornet', 'F8C Lightning', 'Corsair', 'Eclipse', 'Cutlass Blue', 'Hammerhead', 'Polaris').",
                    },
                },
                "required": ["enemy_ship"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "manage_pilot_logbook",
            "description": "Log or summarize the pilot's Star Citizen career & session ledger (cargo purchases/sales, bounty payouts, contract earnings, refinery runs, expenses, or notes) and report net aUEC profit/loss.",
            "parameters": {
                "type": "object",
                "properties": {
                    "action": {
                        "type": "string",
                        "enum": ["add", "summary"],
                        "description": "'add' to record a new aUEC/cargo/bounty/note entry; 'summary' to read out net session profit and recent log entries.",
                    },
                    "category": {
                        "type": "string",
                        "enum": ["cargo_buy", "cargo_sell", "bounty", "contract", "refinery", "expense", "note"],
                    },
                    "summary": {"type": "string", "description": "Concise description of the haul, kill, or event."},
                    "auec_delta": {
                        "type": "integer",
                        "description": "Signed aUEC change (+profit/payout, -purchase/expense, e.g. +245000 or -180000).",
                    },
                    "scu": {"type": "number", "description": "Optional SCU volume."},
                    "location": {"type": "string", "description": "Optional station/planet."},
                },
                "required": ["action"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "manage_kos_list",
            "description": "Manage the pilot's persistent Star Citizen KOS (Kill-On-Sight) & Grudge Dossier: add a griefer/pirate/pad-rammer handle, check if a handle is on the KOS list, list active KOS targets, or remove a handle.",
            "parameters": {
                "type": "object",
                "properties": {
                    "action": {"type": "string", "enum": ["add", "check", "list", "remove"]},
                    "handle": {"type": "string", "description": "Player RSI handle (e.g. 'PadRammer99')."},
                    "reason": {"type": "string", "description": "Why they are marked (e.g. 'Pad-rammed us at Seraphim', 'Mantis snare pirate at Bloom')."},
                    "threat_level": {"type": "string", "enum": ["KOS", "PIRATE", "PAD_RAMMER", "SNARE_CAMPER", "FRIENDLY_ESCORT"]},
                    "last_ship": {"type": "string", "description": "Optional ship they were flying."},
                },
                "required": ["action"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "generate_fixer_contract",
            "description": "Generate, advance, or clear an emergent multi-stage Star Citizen Sandbox Fixer Operation when CIG's in-game contracts bug out! Tailored to your live ship & crew, and plots the operation vector on the 3D Holo-Map.",
            "parameters": {
                "type": "object",
                "properties": {
                    "action": {"type": "string", "enum": ["generate", "advance", "status", "clear"]},
                    "style": {
                        "type": "string",
                        "enum": ["auto", "smuggling", "combat_patrol", "dead_reckoning", "industrial_heist", "pyro_gauntlet"],
                    },
                },
                "required": ["action"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "split_crew_payout",
            "description": "Calculate exact multi-crew aUEC loot/cargo payout shares with Star Citizen's 0.5% Mo.Trader transfer fee, reimbursing the ship captain's upfront investment first! Automatically includes aboard ship crew & Squad Lobby peers if crew_handles is omitted.",
            "parameters": {
                "type": "object",
                "properties": {
                    "gross_revenue_auec": {"type": "integer", "description": "Total payout or cargo sale revenue in aUEC."},
                    "upfront_cost_auec": {"type": "integer", "description": "Captain's upfront cargo buy-in / refinery / fuel cost to reimburse first (default 0)."},
                    "crew_handles": {
                        "type": "string",
                        "description": "Optional comma-separated crew handles to pay (e.g. 'WingmanBeta, Bravo-1'). Auto-uses aboard Game.log crew + Encrypted Lobby peers if omitted.",
                    },
                    "captain_hull_bonus_pct": {"type": "number", "description": "Optional extra captain hull/maintenance percentage 0-30 (default 0)."},
                },
                "required": ["gross_revenue_auec"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "run_cockpit_macro",
            "description": "Execute a safe, chained Star Citizen cockpit readiness sequence in one command: 'red_alert' (SCM + Shields Max + Equalize + Lock Hostile), 'evade_torpedo' (Decoy + Noise + NAV + Thrusters Max), 'prepare_dustoff', 'landing_configuration', or 'mining_rig_hot'.",
            "parameters": {
                "type": "object",
                "properties": {
                    "macro": {
                        "type": "string",
                        "enum": ["red_alert", "evade_torpedo", "prepare_dustoff", "landing_configuration", "mining_rig_hot"],
                    },
                },
                "required": ["macro"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "manage_asop_and_klescher",
            "description": "Start a Star Citizen ASOP ship insurance claim countdown (stock or expedited) OR calculate exact Klescher Aberdeen prison merits, Hadanite gems, and O2 kiosk repairs needed for immediate release.",
            "parameters": {
                "type": "object",
                "properties": {
                    "mode": {"type": "string", "enum": ["start_asop_claim", "klescher_parole"]},
                    "ship_name": {"type": "string", "description": "Ship being claimed at ASOP (e.g. 'RSI Galaxy', 'Perseus', 'Gladius')."},
                    "expedited": {"type": "boolean", "description": "True if the pilot paid the ASOP expedite fee."},
                    "sentence_hours": {"type": "number", "description": "Klescher sentence hours remaining."},
                    "sentence_minutes": {"type": "number", "description": "Klescher sentence minutes remaining."},
                    "current_merits": {"type": "integer", "description": "Merits already held in prison wallet."},
                },
                "required": ["mode"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "quantum_bridge_entertainment",
            "description": "Kill downtime during long Pyro/Stanton Quantum jumps or ASOP waits: launch a Star Citizen trivia question ('trivia'), grade the pilot's trivia answer ('answer'), or deliver a deep-space lore briefing ('lore').",
            "parameters": {
                "type": "object",
                "properties": {
                    "mode": {"type": "string", "enum": ["trivia", "answer", "lore"]},
                    "guess": {"type": "string", "description": "Pilot's answer when mode='answer'."},
                },
                "required": ["mode"],
            },
        },
    },
]

# HARD IMMUTABLE SAFEGUARD LIST — LLM can NEVER modify credentials, endpoints, DB, or StarCitizen.exe!
PROTECTED_SETTING_KEYS = frozenset(
    {
        "openrouter_api_key",
        "elevenlabs_api_key",
        "player2_game_key",
        "player2_base_url",
        "player2_mcp_url",
        "star_citizen_exe_path",
        "grpc_target",
        "spotify_client_id",
        "spotify_redirect_uri",
        "spotify_access_token",
        "spotify_refresh_token",
        "spotify_token_expires_at",
        "db_path",
        "api_key",
        "exe_path",
        "game_exe",
    }
)

PERSONA_SETTING_KEYS = frozenset(
    {
        "ai_name",
        "pilot_name",
        "tone",
        "verbosity",
        "question_style",
        "humor_style",
        "custom_rules",
        "persona_summary",
    }
)

VALID_ELEVENLABS_MODELS = frozenset(
    {"eleven_multilingual_v2", "eleven_flash_v2_5", "eleven_turbo_v2_5", "eleven_monolingual_v1"}
)


class LLMRouter:
    """Routes compiled prompts to Player2, OpenRouter, or Demo Co-Pilot and executes tool calls."""

    def __init__(
        self,
        config: AetherConfig,
        store: MemoryStore,
        executor: ActionExecutor,
        spotify: SpotifyConnector | None = None,
        voice: VoiceEngine | None = None,
        timers: QuantaniumTimerManager | None = None,
        uex: UexTradeAdvisor | None = None,
        fixer: FixerSandboxManager | None = None,
        radio: QuantumBridgeRadio | None = None,
        crew_provider: Callable[[], list[str]] | None = None,
        kos_broadcast_hook: Callable[[str], None] | None = None,
    ) -> None:
        self.config = config
        self.store = store
        self.executor = executor
        self.spotify = spotify
        self.voice = voice
        self.timers = timers or QuantaniumTimerManager()
        self.uex = uex or UexTradeAdvisor()
        self.fixer = fixer or FixerSandboxManager()
        self.radio = radio or QuantumBridgeRadio()
        self._crew_provider = crew_provider
        self._kos_broadcast_hook = kos_broadcast_hook
        self.catalog = OpenRouterCatalogAndAuth(self.config)
        # Persistent keep-alive HTTP pool avoids repeated TCP handshakes on Player2 / OpenRouter calls
        self._http = httpx.AsyncClient(
            timeout=35.0,
            limits=httpx.Limits(max_keepalive_connections=12, max_connections=24),
        )

    def _player2_chat_headers(self, resource: str) -> dict[str, str]:
        """Strict Player2 headers: player2-game-key + player2-resource + optional per-call player2-suggested-model."""
        headers = {
            "Content-Type": "application/json",
            "player2-game-key": self.config.player2_game_key,
            "player2-resource": resource,
        }
        if self.config.player2_model.strip():
            headers["player2-suggested-model"] = self.config.player2_model.strip()
        return headers

    async def list_models(self, provider: str, force_refresh: bool = False) -> list[dict[str, Any]]:
        """List available models with capability/speed/cost tags for Player2 or OpenRouter."""
        prov = provider.lower()
        if prov == "player2":
            base = self.config.player2_base_url.rstrip("/")
            models: list[dict[str, Any]] = [
                {
                    "id": "",
                    "name": "Player2 App Default (Recommended)",
                    "category": "Local Player2 Routing",
                    "tags": ["voice-copilot", "tool-calling", "fast"],
                    "supports_tools": True,
                    "price_label": "Player2 Joules",
                    "detail": "Uses your active Player2 App choice",
                }
            ]
            try:
                async with httpx.AsyncClient(timeout=5.0) as client:
                    resp = await client.get(
                        f"{base}/v1/catalog/models",
                        params={"kind": "llm"},
                        headers={"player2-game-key": self.config.player2_game_key},
                    )
                    if resp.status_code == 200:
                        for m in resp.json().get("data", []):
                            price = m.get("price") or {}
                            detail = f"{price.get('joules', '?')} J/{price.get('per', '1k')}"
                            if m.get("patron_only"):
                                detail = f"Patron · {detail}"
                            models.append(
                                {
                                    "id": m.get("id", ""),
                                    "name": m.get("name", m.get("id", "")),
                                    "category": "Player2 Catalog",
                                    "tags": ["tool-calling", "voice-copilot"],
                                    "supports_tools": True,
                                    "price_label": detail,
                                    "detail": detail,
                                }
                            )
            except Exception:
                pass
            return models

        if prov == "openrouter":
            return await self.catalog.get_catalog(force_refresh=force_refresh)

        return [
            {
                "id": "demo",
                "name": "Built-in Offline Demo Co-Pilot",
                "category": "Offline Fallback",
                "tags": ["ultra-fast", "free"],
                "supports_tools": True,
                "price_label": "FREE",
                "detail": "Zero API keys",
            }
        ]

    async def respond(
        self,
        compiled: CompiledPrompt,
        recent_history: list[dict[str, str]],
        telemetry_snapshot: dict[str, Any],
        fleet_snapshot: list[dict[str, Any]],
    ) -> dict[str, Any]:
        provider = self.config.llm_provider.lower()
        if provider == "player2":
            return await self._call_openai_compat(
                base_url=f"{self.config.player2_base_url.rstrip('/')}/v1/chat/completions",
                headers=self._player2_chat_headers("copilot-chat"),
                model=None,
                provider_label="player2",
                compiled=compiled,
                recent_history=recent_history,
                telemetry_snapshot=telemetry_snapshot,
                fleet_snapshot=fleet_snapshot,
            )

        if provider == "openrouter" and self.config.openrouter_api_key:
            return await self._call_openai_compat(
                base_url="https://openrouter.ai/api/v1/chat/completions",
                headers={
                    "Content-Type": "application/json",
                    "Authorization": f"Bearer {self.config.openrouter_api_key}",
                    "HTTP-Referer": "https://github.com/KennyG1990/aether-sc-companion",
                    "X-Title": "AETHER Star Citizen AI Companion",
                },
                model=self.config.openrouter_model,
                provider_label="openrouter",
                compiled=compiled,
                recent_history=recent_history,
                telemetry_snapshot=telemetry_snapshot,
                fleet_snapshot=fleet_snapshot,
            )

        return await self._demo_respond(compiled, telemetry_snapshot, fleet_snapshot)

    async def generate_calibration_briefing(self, diagnostics: dict[str, Any]) -> tuple[str, str]:
        """Deliver a sharp post-calibration ship readiness briefing honoring the calibrated persona."""
        p = self.config.persona
        sys_msg = (
            f"You are {p.ai_name}, a holographic ship AI speaking to {p.pilot_name}. "
            f"Locked Personality Archetype: {p.archetype or 'Tactical Flight AI'}. "
            f"Tone: {p.tone}. Humor ({p.humor_pct}%): {p.humor_style}. Honesty: {p.honesty_pct}%. Sass: {p.sass_pct}%. Quirk: {p.quirk}. "
            "You have JUST finished your startup calibration sequence. "
            "Deliver a charismatic, unmistakably in-character spoken readiness report in 2 short sentences max (under 42 words) based STRICTLY on the real diagnostic JSON below. "
            "Briefly flaunt your personality (and optionally mention your Humor/Honesty %) while reporting real shields, fuel, and Star Citizen link state. "
            f"End with 'All systems green, {p.pilot_name}.' if alert_level is NOMINAL, otherwise call out the active alert."
        )
        user_msg = f"Real calibration diagnostics:\n{json.dumps(diagnostics, indent=2)}"

        provider = self.config.llm_provider.lower()
        try:
            if provider == "player2":
                async with httpx.AsyncClient(timeout=22.0) as client:
                    r = await client.post(
                        f"{self.config.player2_base_url.rstrip('/')}/v1/chat/completions",
                        headers=self._player2_chat_headers("calibration-briefing"),
                        json={
                            "messages": [
                                {"role": "system", "content": sys_msg},
                                {"role": "user", "content": user_msg},
                            ],
                            "stream": False,
                            "temperature": 0.6,
                        },
                    )
                    r.raise_for_status()
                    data = r.json()
                    txt = (data["choices"][0]["message"].get("content") or "").strip()
                    model_name = data.get("model", "player2")
                    if txt:
                        return txt, f"player2 ({model_name})"
            elif provider == "openrouter" and self.config.openrouter_api_key:
                async with httpx.AsyncClient(timeout=22.0) as client:
                    r = await client.post(
                        "https://openrouter.ai/api/v1/chat/completions",
                        headers={
                            "Content-Type": "application/json",
                            "Authorization": f"Bearer {self.config.openrouter_api_key}",
                        },
                        json={
                            "model": self.config.openrouter_model,
                            "messages": [
                                {"role": "system", "content": sys_msg},
                                {"role": "user", "content": user_msg},
                            ],
                            "temperature": 0.6,
                            "max_tokens": 220,
                        },
                    )
                    r.raise_for_status()
                    txt = (r.json()["choices"][0]["message"].get("content") or "").strip()
                    if txt:
                        return txt, f"openrouter ({self.config.openrouter_model})"
        except Exception:
            pass

        ship = diagnostics["ship"]
        min_sh = diagnostics["min_shield_pct"]
        fleet_n = diagnostics["fleet_count"]
        mem_n = diagnostics["memory_count"]
        if ship["alert_level"] == "NOMINAL":
            return (
                f"Calibration complete. Neural link nominal, {mem_n} memories indexed, {fleet_n} allied vessels on the Stanton holo-deck, "
                f"shields at {min_sh:.0f} percent and hydrogen at {ship['hydrogen_fuel_pct']:.0f} percent. All systems green, {p.pilot_name}.",
                "deterministic_fallback",
            )
        return (
            f"Calibration complete with active {ship['alert_level']} condition in {ship['zone']}: "
            f"minimum shields {min_sh:.0f} percent, hydrogen {ship['hydrogen_fuel_pct']:.0f} percent. Standing by, {p.pilot_name}.",
            "deterministic_fallback",
        )

    async def synthesize_persona_from_interview(self, answers: dict[str, str]) -> tuple[PersonaProfile, str]:
        """Convert user's Person-to-AI interview answers into a structured PersonaProfile + spoken greeting."""
        ai_name = (answers.get("ai_name") or self.config.persona.ai_name).strip()[:32] or "Aether"
        pilot_name = (answers.get("pilot_name") or self.config.persona.pilot_name).strip()[:32] or "Commander"
        tone = (answers.get("tone") or self.config.persona.tone).strip()
        verbosity = (answers.get("verbosity") or self.config.persona.verbosity).strip()
        question_style = (answers.get("question_style") or self.config.persona.question_style).strip()
        humor_style = (answers.get("humor_style") or self.config.persona.humor_style).strip()
        custom_rules = (answers.get("custom_rules") or self.config.persona.custom_rules).strip()

        summary = (
            f"{ai_name} serves {pilot_name} with a {tone} demeanor. Replies are {verbosity}; "
            f"asks questions in a {question_style} style; humor preference: {humor_style}."
        )
        profile = PersonaProfile(
            ai_name=ai_name,
            pilot_name=pilot_name,
            tone=tone,
            verbosity=verbosity,
            question_style=question_style,
            humor_style=humor_style,
            custom_rules=custom_rules,
            persona_summary=summary,
            calibrated=True,
        )

        # Ask active LLM to deliver a live in-character greeting adopting this brand new persona!
        greeting = (
            f"Personality matrix locked in. Call me {ai_name}, and whenever you say 'Hey {ai_name}', "
            f"I'll be right here, {pilot_name}. All systems green."
        )
        prompt_sys = (
            f"You are {profile.ai_name}, a holographic Star Citizen co-pilot who JUST completed personality calibration with {profile.pilot_name}. "
            f"Adopt this persona IMMEDIATELY: Tone={profile.tone}. Verbosity={profile.verbosity}. "
            f"Question style={profile.question_style}. Humor={profile.humor_style}. Rules={profile.custom_rules}. "
            f"Deliver a charismatic 2-sentence spoken confirmation (under 40 words) acknowledging your name ({profile.ai_name}), "
            f"calling the user '{profile.pilot_name}', and confirming you'll respond when they say 'Hey {profile.ai_name}'."
        )
        try:
            if self.config.llm_provider == "player2":
                async with httpx.AsyncClient(timeout=20.0) as client:
                    r = await client.post(
                        f"{self.config.player2_base_url.rstrip('/')}/v1/chat/completions",
                        headers=self._player2_chat_headers("personality-setup"),
                        json={
                            "messages": [
                                {"role": "system", "content": prompt_sys},
                                {"role": "user", "content": "Confirm personality calibration."},
                            ],
                            "stream": False,
                            "temperature": 0.75,
                        },
                    )
                    if r.status_code == 200:
                        txt = (r.json()["choices"][0]["message"].get("content") or "").strip()
                        if txt:
                            greeting = txt
            elif self.config.llm_provider == "openrouter" and self.config.openrouter_api_key:
                async with httpx.AsyncClient(timeout=20.0) as client:
                    r = await client.post(
                        "https://openrouter.ai/api/v1/chat/completions",
                        headers={
                            "Content-Type": "application/json",
                            "Authorization": f"Bearer {self.config.openrouter_api_key}",
                        },
                        json={
                            "model": self.config.openrouter_model,
                            "messages": [
                                {"role": "system", "content": prompt_sys},
                                {"role": "user", "content": "Confirm personality calibration."},
                            ],
                            "temperature": 0.75,
                            "max_tokens": 180,
                        },
                    )
                    if r.status_code == 200:
                        txt = (r.json()["choices"][0]["message"].get("content") or "").strip()
                        if txt:
                            greeting = txt
        except Exception:
            pass

        return profile, greeting

    async def distill_episode_prose(self, turns: list[dict[str, str]]) -> str | None:
        """Background episode distiller (modeled on x4_AiLive aic_memory.lua MemEpisode).

        Turns a slice of conversation into ONE clean first-person past-tense prose sentence
        preserving names, ships, places, and outcomes — no lists, no brackets, no code syntax.
        """
        if not turns:
            return None
        p = self.config.persona
        lines = []
        for t in turns[-6:]:
            who = p.pilot_name if t.get("role") == "user" else p.ai_name
            lines.append(f"{who}: {t.get('content', '').strip()[:240]}")

        prompt = (
            f"Below is a short exchange between {p.pilot_name} and {p.ai_name}. "
            f"Write ONE concise sentence in {p.ai_name}'s voice (first person, past tense) summarizing what mattered — "
            "any facts learned, ships, friends, jokes, preferences, or orders executed. "
            "Plain natural prose only. No lists, no brackets, no technical codes. Reply with the single sentence only.\n\n"
            + "\n".join(lines)
        )
        try:
            if self.config.llm_provider == "player2":
                async with httpx.AsyncClient(timeout=15.0) as client:
                    r = await client.post(
                        f"{self.config.player2_base_url.rstrip('/')}/v1/chat/completions",
                        headers=self._player2_chat_headers("memory-distill"),
                        json={
                            "messages": [{"role": "system", "content": prompt}],
                            "stream": False,
                            "temperature": 0.3,
                        },
                    )
                    if r.status_code == 200:
                        txt = (r.json()["choices"][0]["message"].get("content") or "").strip().strip('"')
                        if 12 <= len(txt) <= 320 and "[" not in txt and "{" not in txt:
                            return txt
            elif self.config.llm_provider == "openrouter" and self.config.openrouter_api_key:
                async with httpx.AsyncClient(timeout=15.0) as client:
                    r = await client.post(
                        "https://openrouter.ai/api/v1/chat/completions",
                        headers={
                            "Content-Type": "application/json",
                            "Authorization": f"Bearer {self.config.openrouter_api_key}",
                        },
                        json={
                            "model": self.config.openrouter_model,
                            "messages": [{"role": "system", "content": prompt}],
                            "temperature": 0.3,
                            "max_tokens": 120,
                        },
                    )
                    if r.status_code == 200:
                        txt = (r.json()["choices"][0]["message"].get("content") or "").strip().strip('"')
                        if 12 <= len(txt) <= 320 and "[" not in txt and "{" not in txt:
                            return txt
        except Exception:
            pass
        return None

    async def respond_stream(
        self,
        compiled: CompiledPrompt,
        recent_history: list[dict[str, str]],
        telemetry_snapshot: dict[str, Any],
        fleet_snapshot: list[dict[str, Any]],
        on_ui_command: Callable[[dict[str, Any]], Awaitable[None]] | None = None,
    ) -> AsyncGenerator[dict[str, Any], None]:
        """Real-time SSE streaming response: streams tokens live, yields complete sentences for
        parallel ElevenLabs TTS as soon as Sentence 1 finishes, and executes tool calls in a single turn!
        """
        provider = self.config.llm_provider.lower()
        if provider == "player2":
            base_url = f"{self.config.player2_base_url.rstrip('/')}/v1/chat/completions"
            headers = self._player2_chat_headers("copilot-chat")
            model = None
            provider_label = "player2"
        elif provider == "openrouter" and self.config.openrouter_api_key:
            base_url = "https://openrouter.ai/api/v1/chat/completions"
            headers = {
                "Content-Type": "application/json",
                "Authorization": f"Bearer {self.config.openrouter_api_key}",
                "HTTP-Referer": "https://github.com/KennyG1990/aether-sc-companion",
                "X-Title": "AETHER Star Citizen AI Companion",
            }
            model = self.config.openrouter_model
            provider_label = "openrouter"
        else:
            res = await self._demo_respond(compiled, telemetry_snapshot, fleet_snapshot)
            for cmd in res.get("ui_commands") or []:
                if on_ui_command:
                    await on_ui_command(cmd)
                yield {"event": "ui_command", "command": cmd}
            if res.get("reply"):
                yield {"event": "token", "text": res["reply"]}
                yield {"event": "sentence", "text": res["reply"]}
            yield {"event": "done", "result": res}
            return

        messages: list[dict[str, Any]] = [{"role": "system", "content": compiled.system_prompt}]
        for turn in recent_history[-6:]:
            messages.append({"role": turn["role"], "content": turn["content"]})
        messages.append({"role": "user", "content": compiled.user_message})

        allow_tools = not (compiled.truth_check.lie_detected or compiled.truth_check.flipflop_detected)
        payload: dict[str, Any] = {
            "messages": messages,
            "stream": True,
            "temperature": 0.7,
        }
        if allow_tools:
            payload["tools"] = TOOL_DEFINITIONS
            payload["tool_choice"] = "auto"
        if model:
            payload["model"] = model

        full_text = ""
        sent_up_to = 0
        used_model = model or provider_label
        tool_call_acc: dict[int, dict[str, Any]] = {}

        try:
            async with self._http.stream("POST", base_url, headers=headers, json=payload, timeout=35.0) as resp:
                if resp.status_code == 402:
                    msg = f"Player2 Joules balance depleted, {self.config.persona.pilot_name}. Top up in Player2 App or switch to OpenRouter in Config."
                    yield {"event": "token", "text": msg}
                    yield {"event": "sentence", "text": msg}
                    yield {
                        "event": "done",
                        "result": {
                            "reply": msg,
                            "provider_used": f"{provider_label} (402 low joules)",
                            "mood": "FOCUSED",
                            "receipts": [],
                            "saved_memories": [],
                            "ui_commands": [],
                        },
                    }
                    return
                resp.raise_for_status()

                async for raw_line in resp.aiter_lines():
                    line = raw_line.strip()
                    if not line or not line.startswith("data:"):
                        continue
                    data_str = line[5:].strip()
                    if data_str == "[DONE]":
                        break
                    try:
                        chunk = json.loads(data_str)
                    except json.JSONDecodeError:
                        continue

                    if chunk.get("model"):
                        used_model = chunk["model"]
                    choices = chunk.get("choices") or []
                    if not choices:
                        continue
                    delta = choices[0].get("delta") or {}

                    # Accumulate streaming tool calls cleanly
                    for tc_delta in delta.get("tool_calls") or []:
                        idx = int(tc_delta.get("index", 0))
                        slot = tool_call_acc.setdefault(
                            idx,
                            {"id": tc_delta.get("id") or f"call_{idx}", "type": "function", "function": {"name": "", "arguments": ""}},
                        )
                        if tc_delta.get("id"):
                            slot["id"] = tc_delta["id"]
                        fn_d = tc_delta.get("function") or {}
                        if fn_d.get("name"):
                            slot["function"]["name"] += fn_d["name"]
                        if fn_d.get("arguments"):
                            slot["function"]["arguments"] += fn_d["arguments"]

                    # Stream visible text tokens live & flush completed sentences early to ElevenLabs TTS
                    tok = delta.get("content")
                    if tok:
                        full_text += tok
                        # Hide any trailing incomplete "[MOOD:..." bracket from live subtitle/TTS
                        bracket_idx = full_text.rfind("[")
                        hide_tail = bracket_idx != -1 and (
                            "MOOD" in full_text[bracket_idx:].upper() or bracket_idx >= len(full_text) - 10
                        )
                        safe_visible = full_text[:bracket_idx] if hide_tail else full_text
                        clean_vis = re.sub(r"\s*\[MOOD\s*:\s*[A-Za-z_]*\]?\s*", " ", safe_visible, flags=re.IGNORECASE).strip()
                        if clean_vis:
                            yield {"event": "token", "text": clean_vis}

                        # Emit Sentence 1 (and subsequent sentences) to TTS the millisecond punctuation lands!
                        if not tool_call_acc:
                            unspoken = safe_visible[sent_up_to:]
                            m_sent = re.search(r"^(.*?[.!?])(?:\s+|$)", unspoken, re.DOTALL)
                            if m_sent and len(m_sent.group(1).strip()) >= 16:
                                cand = re.sub(r"\s*\[MOOD\s*:\s*[A-Za-z_]*\]?\s*", " ", m_sent.group(1), flags=re.IGNORECASE).strip()
                                if cand:
                                    yield {"event": "sentence", "text": cand}
                                sent_up_to += m_sent.end()

            tool_calls = [tool_call_acc[k] for k in sorted(tool_call_acc.keys()) if tool_call_acc[k]["function"]["name"]]

            if tool_calls:
                reply_text, receipts, saved_memories, ui_commands = await self._execute_tool_batch(
                    tool_calls=tool_calls,
                    choice_content=full_text,
                    messages=messages,
                    base_url=base_url,
                    headers=headers,
                    model=model,
                    provider_label=provider_label,
                    telemetry_snapshot=telemetry_snapshot,
                    fleet_snapshot=fleet_snapshot,
                    on_ui_command=on_ui_command,
                )
                for cmd in ui_commands:
                    yield {"event": "ui_command", "command": cmd}
                clean_reply, mood = self._extract_and_infer_mood(
                    reply_text, compiled.user_message, telemetry_snapshot, receipts
                )
                if compiled.truth_check.deterministic_mood:
                    mood = compiled.truth_check.deterministic_mood
                yield {"event": "token", "text": clean_reply}
                if clean_reply:
                    yield {"event": "sentence", "text": clean_reply}
                yield {
                    "event": "done",
                    "result": {
                        "reply": clean_reply,
                        "provider_used": f"{provider_label} ({used_model})",
                        "mood": mood,
                        "receipts": receipts,
                        "saved_memories": saved_memories,
                        "ui_commands": ui_commands,
                    },
                }
                return

            # Pure conversational streamed turn: flush any remaining unspoken tail
            reply_raw = full_text.strip() or f"Standing by, {self.config.persona.pilot_name}."
            clean_reply, mood = self._extract_and_infer_mood(reply_raw, compiled.user_message, telemetry_snapshot, [])
            if compiled.truth_check.deterministic_mood:
                mood = compiled.truth_check.deterministic_mood
            tail = re.sub(r"\s*\[MOOD\s*:\s*[A-Za-z_]+\]\s*", " ", full_text[sent_up_to:], flags=re.IGNORECASE).strip()
            if tail:
                yield {"event": "sentence", "text": tail}
            elif sent_up_to == 0 and clean_reply:
                yield {"event": "sentence", "text": clean_reply}

            yield {"event": "token", "text": clean_reply}
            yield {
                "event": "done",
                "result": {
                    "reply": clean_reply,
                    "provider_used": f"{provider_label} ({used_model})",
                    "mood": mood,
                    "receipts": [],
                    "saved_memories": [],
                    "ui_commands": [],
                },
            }
        except Exception as exc:
            fallback = await self._demo_respond(compiled, telemetry_snapshot, fleet_snapshot)
            fallback["provider_used"] = f"demo_fallback ({provider_label} err: {exc.__class__.__name__})"
            for cmd in fallback.get("ui_commands") or []:
                if on_ui_command:
                    await on_ui_command(cmd)
                yield {"event": "ui_command", "command": cmd}
            if fallback.get("reply"):
                yield {"event": "token", "text": fallback["reply"]}
                yield {"event": "sentence", "text": fallback["reply"]}
            yield {"event": "done", "result": fallback}

    async def _execute_tool_batch(
        self,
        tool_calls: list[dict[str, Any]],
        choice_content: str,
        messages: list[dict[str, Any]],
        base_url: str,
        headers: dict[str, str],
        model: str | None,
        provider_label: str,
        telemetry_snapshot: dict[str, Any],
        fleet_snapshot: list[dict[str, Any]],
        on_ui_command: Callable[[dict[str, Any]], Awaitable[None]] | None = None,
    ) -> tuple[str, list[dict[str, Any]], list[dict[str, Any]], list[dict[str, Any]]]:
        """Execute LLM tool calls and resolve spoken confirmation in ONE SINGLE TURN (eliminating
        the slow 2nd LLM round-trip while preserving 100% Transition Authority truthfulness)."""
        receipts: list[dict[str, Any]] = []
        saved_memories: list[dict[str, Any]] = []
        ui_commands: list[dict[str, Any]] = []
        llm_spoken_candidates: list[str] = []

        messages.append(
            {
                "role": "assistant",
                "content": choice_content or "",
                "tool_calls": tool_calls,
            }
        )

        for idx, tc in enumerate(tool_calls):
            fn_name = tc["function"]["name"]
            raw_args = tc["function"].get("arguments") or "{}"
            if isinstance(raw_args, dict):
                args = raw_args
            else:
                try:
                    args = json.loads(raw_args)
                except json.JSONDecodeError:
                    args = {}

            spoken_hint = str(args.get("spoken_reply") or "").strip()
            if spoken_hint:
                llm_spoken_candidates.append(spoken_hint)

            if fn_name == "trigger_game_action":
                action_id = str(args.get("action_id", ""))
                rcpt = self.executor.execute(action_id, source=f"{provider_label}_tool")
                receipts.append(rcpt)
                tool_out = json.dumps(rcpt)
            elif fn_name == "save_memory":
                mem_content = str(args.get("content", "")).strip()
                mem_domain = str(args.get("domain", "episodic")).strip().lower()
                # Auto-promote behavioral / communication style directives directly into Living Personality!
                low_c = mem_content.lower()
                personality_cues = (
                    "speak ",
                    "talk ",
                    "plainly",
                    "no statistics",
                    "no stats",
                    "without statistics",
                    "don't give me stat",
                    "question me",
                    "confirm before",
                    "call out",
                    "warn me",
                    "incoming missile",
                    "address me",
                    "be more ",
                    "be less ",
                    "tone",
                    "sarcas",
                    "blunt",
                    "casual",
                    "percentage",
                    "stop mentioning",
                    "don't mention",
                    "do not mention",
                    "stop warning",
                    "don't warn",
                    "shut up about",
                    "ignore shield",
                    "ignore fuel",
                    "not mention",
                    "avoid mentioning",
                    "name of his ship",
                    "name of their ship",
                    "by ship name",
                    "just tell me his name",
                    "just his name",
                    "just their name",
                    "by name only",
                )
                if mem_domain != "personality" and any(cue in low_c for cue in personality_cues):
                    mem_domain = "personality"

                mem = self.store.add_memory(
                    content=mem_content,
                    domain=mem_domain,
                    truth_class="user_claim",
                    provenance="pilot_personality" if mem_domain == "personality" else "pilot_voice",
                )
                saved_memories.append(mem)
                rcpt = self.store.record_receipt(
                    action_id="personality:evolve" if mem_domain == "personality" else "memory:save",
                    parameters={"domain": mem_domain},
                    status="CONFIRMED",
                    reason=(
                        f"Personality updated: {mem['content'][:110]}"
                        if mem_domain == "personality"
                        else f"Committed to memory: {mem['content'][:110]}"
                    ),
                    source=f"{provider_label}_tool",
                )
                receipts.append(rcpt)
                tool_out = json.dumps({"saved": True, "id": mem["id"], "domain": mem_domain})
            elif fn_name == "spotify_control" and self.spotify is not None:
                sp_cmd = str(args.get("command", "play"))
                sp_query = str(args.get("query", ""))
                sp_type = str(args.get("media_type", "track"))
                sp_vol = args.get("volume_pct")
                ok, detail, meta = await self.spotify.execute_command(
                    command=sp_cmd,
                    query=sp_query,
                    media_type=sp_type,
                    volume_pct=int(sp_vol) if sp_vol is not None else None,
                )
                rcpt = self.store.record_receipt(
                    action_id=f"spotify:{sp_cmd}",
                    parameters=meta,
                    status="CONFIRMED" if ok else "FAILED",
                    reason=detail,
                    source=f"{provider_label}_tool",
                )
                receipts.append(rcpt)
                tool_out = json.dumps(rcpt)
            elif fn_name == "change_voice" and self.voice is not None:
                rcpt, cmds = await self._execute_change_voice(args, provider_label)
                receipts.append(rcpt)
                ui_commands.extend(cmds)
                for c in cmds:
                    if on_ui_command:
                        await on_ui_command(c)
                tool_out = json.dumps(rcpt)
            elif fn_name == "control_hologram":
                rcpt, cmds = self._execute_control_hologram(
                    args, telemetry_snapshot, fleet_snapshot, provider_label
                )
                receipts.append(rcpt)
                ui_commands.extend(cmds)
                for c in cmds:
                    if on_ui_command:
                        await on_ui_command(c)
                tool_out = json.dumps(rcpt)
            elif fn_name == "control_settings":
                rcpt, cmds = self._execute_control_settings(args, provider_label)
                receipts.append(rcpt)
                ui_commands.extend(cmds)
                for c in cmds:
                    if on_ui_command:
                        await on_ui_command(c)
                tool_out = json.dumps(rcpt)
            elif fn_name == "set_clock":
                rcpt, cmds = self._execute_set_clock(args, provider_label)
                receipts.append(rcpt)
                ui_commands.extend(cmds)
                for c in cmds:
                    if on_ui_command:
                        await on_ui_command(c)
                tool_out = json.dumps(rcpt)
            elif fn_name == "set_personality_sliders":
                rcpt, cmds = self._execute_set_personality_sliders(args, provider_label)
                receipts.append(rcpt)
                ui_commands.extend(cmds)
                for c in cmds:
                    if on_ui_command:
                        await on_ui_command(c)
                tool_out = json.dumps(rcpt)
            elif fn_name == "manage_timers":
                rcpt, cmds = self._execute_manage_timers(args, provider_label)
                receipts.append(rcpt)
                ui_commands.extend(cmds)
                for c in cmds:
                    if on_ui_command:
                        await on_ui_command(c)
                tool_out = json.dumps(rcpt)
            elif fn_name == "query_trade_routes":
                rcpt, trade_spoken = await self._execute_query_trade_routes(args, provider_label)
                receipts.append(rcpt)
                # Always speak exact live calculated SCU/profit numbers rather than a generic pre-tool guess!
                llm_spoken_candidates = [trade_spoken]
                tool_out = json.dumps(rcpt)
            elif fn_name == "propose_model_switch":
                rcpt = await self._execute_propose_model_switch(args, provider_label)
                receipts.append(rcpt)
                tool_out = json.dumps(rcpt)
            elif fn_name == "plan_quantum_route":
                rcpt, qt_spoken, qt_cmds = self._execute_plan_quantum_route(args, telemetry_snapshot, provider_label)
                receipts.append(rcpt)
                ui_commands.extend(qt_cmds)
                for c in qt_cmds:
                    if on_ui_command:
                        await on_ui_command(c)
                llm_spoken_candidates = [qt_spoken]
                tool_out = json.dumps(rcpt)
            elif fn_name == "analyze_mining_rock":
                rcpt, mine_spoken = self._execute_analyze_mining_rock(args, provider_label)
                receipts.append(rcpt)
                llm_spoken_candidates = [mine_spoken]
                tool_out = json.dumps(rcpt)
            elif fn_name == "analyze_combat_threat":
                rcpt, cbt_spoken = self._execute_analyze_combat_threat(args, provider_label)
                receipts.append(rcpt)
                llm_spoken_candidates = [cbt_spoken]
                tool_out = json.dumps(rcpt)
            elif fn_name == "manage_pilot_logbook":
                rcpt, log_spoken, log_cmds = self._execute_manage_pilot_logbook(args, telemetry_snapshot, provider_label)
                receipts.append(rcpt)
                ui_commands.extend(log_cmds)
                for c in log_cmds:
                    if on_ui_command:
                        await on_ui_command(c)
                llm_spoken_candidates = [log_spoken]
                tool_out = json.dumps(rcpt)
            elif fn_name == "manage_kos_list":
                rcpt, kos_spoken, kos_cmds = self._execute_manage_kos_list(args, telemetry_snapshot, provider_label)
                receipts.append(rcpt)
                ui_commands.extend(kos_cmds)
                for c in kos_cmds:
                    if on_ui_command:
                        await on_ui_command(c)
                llm_spoken_candidates = [kos_spoken]
                tool_out = json.dumps(rcpt)
            elif fn_name == "generate_fixer_contract":
                rcpt, fix_spoken, fix_cmds = self._execute_generate_fixer_contract(args, telemetry_snapshot, fleet_snapshot, provider_label)
                receipts.append(rcpt)
                ui_commands.extend(fix_cmds)
                for c in fix_cmds:
                    if on_ui_command:
                        await on_ui_command(c)
                llm_spoken_candidates = [fix_spoken]
                tool_out = json.dumps(rcpt)
            elif fn_name == "split_crew_payout":
                rcpt, split_spoken = self._execute_split_crew_payout(args, fleet_snapshot, provider_label)
                receipts.append(rcpt)
                llm_spoken_candidates = [split_spoken]
                tool_out = json.dumps(rcpt)
            elif fn_name == "run_cockpit_macro":
                macro_res = execute_cockpit_macro(str(args.get("macro") or "red_alert"), self.executor, source=f"{provider_label}_macro")
                receipts.extend(macro_res["receipts"])
                llm_spoken_candidates = [f"{macro_res['spoken']} [MOOD:{macro_res['mood']}]"]
                tool_out = json.dumps(macro_res)
            elif fn_name == "manage_asop_and_klescher":
                rcpt, ak_spoken, ak_cmds = self._execute_manage_asop_and_klescher(args, provider_label)
                receipts.append(rcpt)
                ui_commands.extend(ak_cmds)
                for c in ak_cmds:
                    if on_ui_command:
                        await on_ui_command(c)
                llm_spoken_candidates = [ak_spoken]
                tool_out = json.dumps(rcpt)
            elif fn_name == "quantum_bridge_entertainment":
                rcpt, qb_spoken = self._execute_quantum_bridge_entertainment(args, provider_label)
                receipts.append(rcpt)
                llm_spoken_candidates = [qb_spoken]
                tool_out = json.dumps(rcpt)
            else:
                tool_out = json.dumps({"error": f"Unknown tool {fn_name}"})

            messages.append(
                {
                    "role": "tool",
                    "tool_call_id": tc.get("id") or f"call_{idx}",
                    "content": tool_out,
                }
            )

        pilot = self.config.persona.pilot_name

        # 1. Safety Gate or Safeguard blocks ALWAYS override spoken_reply deterministically (zero 2nd LLM wait!)
        pending = [r for r in receipts if r.get("status") == "PENDING_CONFIRMATION"]
        if pending:
            mdl_pending = next((r for r in pending if str(r.get("action_id", "")).startswith("switch_model:")), None)
            if mdl_pending:
                prm = mdl_pending.get("parameters") or {}
                mname = prm.get("model_name") or prm.get("model_id") or "selected model"
                tags_txt = ", ".join((prm.get("tags") or [])[:4]).replace("-", " ")
                price_txt = prm.get("price_label") or ""
                no_tool_warn = (
                    " Heads up: this model lacks tool calling, so ship and hologram voice controls would pause while active."
                    if not prm.get("supports_tools", True)
                    else ""
                )
                return (
                    f"Best match is {mname} — tagged {tags_txt} at {price_txt}.{no_tool_warn} "
                    f"Confirm or abort before I switch models, {pilot}. [MOOD:FOCUSED]",
                    receipts,
                    saved_memories,
                    ui_commands,
                )
            acts = ", ".join(r["action_id"].replace("_", " ") for r in pending)
            return (
                f"Safety Gate engaged for {acts}, {pilot}. Confirm or abort before I execute that. [MOOD:FOCUSED]",
                receipts,
                saved_memories,
                ui_commands,
            )

        blocked = [r for r in receipts if r.get("status") == "BLOCKED_SAFEGUARD"]
        if blocked:
            if blocked[0].get("action_id") == "clock:set":
                return (
                    f"{blocked[0].get('reason', f'I can only change my own internal clock, {pilot} — not your Windows system time.')} [MOOD:FOCUSED]",
                    receipts,
                    saved_memories,
                    ui_commands,
                )
            return (
                f"I can't modify protected credentials or the game executable, {pilot} — those are locked by safeguard so I can't break myself. [MOOD:FOCUSED]",
                receipts,
                saved_memories,
                ui_commands,
            )

        failed = [r for r in receipts if r.get("status") == "FAILED"]
        if failed:
            return (
                f"{failed[0].get('reason', 'Action failed.')} [MOOD:FOCUSED]",
                receipts,
                saved_memories,
                ui_commands,
            )

        # 2. All tools CONFIRMED -> instant single-turn confirmation! (Saves 4-7 seconds!)
        # If the model gave us its own in-character spoken_reply (or choice text), speak it right away!
        if llm_spoken_candidates:
            # Make sure voice switches with an approximate accent stay truthful
            voice_rcpt = next((r for r in receipts if r.get("action_id") == "voice:change"), None)
            if voice_rcpt and "closest match" in (voice_rcpt.get("reason") or ""):
                return f"{voice_rcpt['reason']} [MOOD:HAPPY]", receipts, saved_memories, ui_commands
            return " ".join(llm_spoken_candidates), receipts, saved_memories, ui_commands

        if choice_content and len(choice_content.strip()) >= 4:
            return choice_content.strip(), receipts, saved_memories, ui_commands

        # Crisp deterministic fallback directly from verified Transition Authority receipts
        if receipts:
            summary = " ".join(r.get("reason", "") for r in receipts if r.get("reason")).strip()
            if summary:
                return f"{summary} [MOOD:CALM]", receipts, saved_memories, ui_commands

        return f"Done, {pilot}. [MOOD:CALM]", receipts, saved_memories, ui_commands

    async def _call_openai_compat(
        self,
        base_url: str,
        headers: dict[str, str],
        model: str | None,
        provider_label: str,
        compiled: CompiledPrompt,
        recent_history: list[dict[str, str]],
        telemetry_snapshot: dict[str, Any],
        fleet_snapshot: list[dict[str, Any]],
    ) -> dict[str, Any]:
        messages: list[dict[str, Any]] = [{"role": "system", "content": compiled.system_prompt}]
        for turn in recent_history[-6:]:
            messages.append({"role": turn["role"], "content": turn["content"]})
        messages.append({"role": "user", "content": compiled.user_message})

        allow_tools = not (compiled.truth_check.lie_detected or compiled.truth_check.flipflop_detected)
        payload: dict[str, Any] = {
            "messages": messages,
            "stream": False,
            "temperature": 0.7,
        }
        if allow_tools:
            payload["tools"] = TOOL_DEFINITIONS
            payload["tool_choice"] = "auto"
        if model:
            payload["model"] = model

        try:
            resp = await self._http.post(base_url, headers=headers, json=payload, timeout=35.0)
            if resp.status_code == 402:
                return {
                    "reply": f"Player2 Joules balance depleted, {self.config.persona.pilot_name}. Top up in the Player2 App (player2://ai-power) or switch to OpenRouter in Config.",
                    "provider_used": f"{provider_label} (402 low joules)",
                    "mood": "FOCUSED",
                    "receipts": [],
                    "saved_memories": [],
                    "ui_commands": [],
                }
            resp.raise_for_status()
            data = resp.json()
            used_model = data.get("model") or model or provider_label
            choice = data["choices"][0]["message"]
            tool_calls = choice.get("tool_calls") or []

            if tool_calls:
                reply_text, receipts, saved_memories, ui_commands = await self._execute_tool_batch(
                    tool_calls=tool_calls,
                    choice_content=choice.get("content") or "",
                    messages=messages,
                    base_url=base_url,
                    headers=headers,
                    model=model,
                    provider_label=provider_label,
                    telemetry_snapshot=telemetry_snapshot,
                    fleet_snapshot=fleet_snapshot,
                )
            else:
                receipts, saved_memories, ui_commands = [], [], []
                reply_text = (choice.get("content") or f"Standing by, {self.config.persona.pilot_name}.").strip()

            clean_reply, mood = self._extract_and_infer_mood(
                reply_text,
                compiled.user_message,
                telemetry_snapshot,
                receipts,
            )
            if compiled.truth_check.deterministic_mood:
                mood = compiled.truth_check.deterministic_mood
            return {
                "reply": clean_reply,
                "provider_used": f"{provider_label} ({used_model})",
                "mood": mood,
                "receipts": receipts,
                "saved_memories": saved_memories,
                "ui_commands": ui_commands,
            }
        except Exception as exc:
            fallback = await self._demo_respond(compiled, telemetry_snapshot, fleet_snapshot)
            fallback["provider_used"] = f"demo_fallback ({provider_label} err: {exc.__class__.__name__})"
            return fallback

    async def _execute_change_voice(
        self, args: dict[str, Any], provider_label: str
    ) -> tuple[dict[str, Any], list[dict[str, Any]]]:
        query = str(args.get("query") or "choose_for_myself")
        tts_provider = args.get("tts_provider")
        ok, detail, meta = await self.voice.find_and_set_voice(  # type: ignore[union-attr]
            query=query,
            tts_provider=str(tts_provider) if tts_provider else None,
        )
        rcpt = self.store.record_receipt(
            action_id="voice:change",
            parameters=meta,
            status="CONFIRMED" if ok else "FAILED",
            reason=detail,
            source=f"{provider_label}_tool",
        )
        cmds: list[dict[str, Any]] = []
        if ok:
            cmds.append({"type": "config_updated", "voice": meta})
        return rcpt, cmds

    def _execute_control_hologram(
        self,
        args: dict[str, Any],
        telemetry_snapshot: dict[str, Any],
        fleet_snapshot: list[dict[str, Any]],
        provider_label: str,
    ) -> tuple[dict[str, Any], list[dict[str, Any]]]:
        action = str(args.get("action") or "open").strip().lower()
        target = str(args.get("target") or "").strip()
        steps = max(1, min(4, int(args.get("steps") or 1)))
        view_mode = str(args.get("view_mode") or "fleet").strip().lower()

        # Smart auto-upgrade: if caller passes action='open' WITH a target, focus that target directly!
        if action == "open" and target:
            t_low = target.lower()
            is_ally = t_low in {"friend", "my friend", "ally", "wingman"} or any(
                t_low in f"{a.get('callsign','')} {a.get('pilot_name','')} {a.get('ship_name','')}".lower()
                for a in fleet_snapshot
            )
            action = "focus_ally" if is_ally else "focus_planet"

        resolved_target = target
        detail = f"Hologram command '{action}' dispatched."

        if action == "focus_self":
            planet = str(telemetry_snapshot.get("planet") or "Crusader")
            zone = str(telemetry_snapshot.get("zone") or f"{planet} Orbit")
            resolved_target = planet
            detail = f"Opened Star Citizen holo-map and zoomed into your live ship grid at {zone}."
        elif action == "focus_ally":
            matched = None
            t_low = target.lower()
            # 1. Exact/substring match on callsign, pilot name, ship name, or squad
            if t_low and t_low not in {"friend", "my friend", "ally", "wingman", "buddy", "squadmate", "teammate"}:
                for a in fleet_snapshot:
                    blob = f"{a.get('callsign','')} {a.get('pilot_name','')} {a.get('ship_name','')} {a.get('squad','')}".lower()
                    if t_low in blob:
                        matched = a
                        break
            # 2. Generic "my friend" -> prioritize real relayed friend clients first, else first active ally
            if matched is None and fleet_snapshot:
                relayed = [a for a in fleet_snapshot if a.get("relay_source") not in (None, "", "simulator")]
                matched = relayed[0] if relayed else fleet_snapshot[0]

            if matched:
                resolved_target = str(matched["callsign"])
                detail = (
                    f"Snapped hologram to connected ally {matched['callsign']} ({matched['ship_name']}) "
                    f"in {matched['zone']} — shields {matched['shields_pct']:.0f}%, status {matched['status']}."
                )
            else:
                detail = "Opened hologram, but no allied vessels are currently connected to the fleet relay."
        elif action == "focus_planet":
            resolved_target = target or str(telemetry_snapshot.get("planet") or "Crusader")
            detail = f"Focused Star Citizen 3D holo-map on {resolved_target}."
        elif action == "switch_system":
            sys_clean = (target or "Stanton").strip().title()
            if sys_clean.lower() not in {"stanton", "pyro", "nyx"}:
                sys_clean = "Pyro" if "pyro" in sys_clean.lower() else ("Nyx" if "nyx" in sys_clean.lower() else "Stanton")
            resolved_target = sys_clean
            detail = f"Switched 3D Holographic Astrograph to {sys_clean} System."
        elif action == "focus_corpse":
            detail = "Centered 3D Holographic Map on your last recorded Corpse Recovery Beacon."
        elif action == "zoom_in":
            detail = f"Zoomed holo-map closer ({steps} step{'s' if steps > 1 else ''})."
        elif action == "zoom_out":
            detail = f"Zoomed holo-map further out ({steps} step{'s' if steps > 1 else ''})."
        elif action == "reset_view":
            detail = "Reset holo-map to full Stanton system overview."
        elif action == "open":
            detail = "Switched display to Star Citizen 3D Hologram view."
        elif action == "close":
            detail = "Returned display to AETHER acoustic core view."
        elif action == "set_view_mode":
            detail = f"Switched hologram projection to {'Own Ship Tactical Wireframe' if view_mode == 'ship' else 'Stanton Fleet Hologram'}."

        cmd = {
            "type": "hologram_command",
            "action": action,
            "target": resolved_target,
            "steps": steps,
            "view_mode": view_mode,
        }
        rcpt = self.store.record_receipt(
            action_id=f"hologram:{action}",
            parameters={"target": resolved_target, "steps": steps, "view_mode": view_mode},
            status="CONFIRMED",
            reason=detail,
            source=f"{provider_label}_tool",
        )
        return rcpt, [cmd]

    def _execute_control_settings(
        self, args: dict[str, Any], provider_label: str
    ) -> tuple[dict[str, Any], list[dict[str, Any]]]:
        ui_action = str(args.get("ui_action") or "none").strip().lower()
        tab = str(args.get("tab") or "").strip().lower()
        updates = args.get("updates") if isinstance(args.get("updates"), dict) else {}

        cmds: list[dict[str, Any]] = []
        applied: dict[str, Any] = {}
        blocked: list[str] = []
        notes: list[str] = []

        if ui_action in {"open_settings", "close_settings", "switch_tab", "start_calibration", "open_personality_interview"}:
            cmds.append({"type": "ui_nav", "action": ui_action, "tab": tab or None})
            notes.append(f"UI -> {ui_action}" + (f" ({tab})" if tab else ""))
        elif tab in {"config", "persona", "tactical", "systems", "rag", "receipts", "api"}:
            cmds.append({"type": "ui_nav", "action": "switch_tab", "tab": tab})
            notes.append(f"Opened Settings -> {tab}")

        def _is_protected(k: str) -> bool:
            kl = k.lower().strip()
            if kl in PROTECTED_SETTING_KEYS:
                return True
            return any(tok in kl for tok in ("api_key", "secret", "token", "exe", "game_key", "base_url", "mcp_url", "grpc_target", "db_path"))

        for raw_key, val in updates.items():
            key = str(raw_key).strip()
            if _is_protected(key):
                blocked.append(f"{key} (protected safeguard — edit manually)")
                continue

            if key in PERSONA_SETTING_KEYS:
                sval = str(val).strip()
                if not sval or len(sval) > 300:
                    blocked.append(f"{key} (invalid empty/oversized value)")
                    continue
                if key in {"ai_name", "pilot_name"} and len(sval) > 32:
                    sval = sval[:32]
                setattr(self.config.persona, key, sval)
                applied[key] = sval
            elif key in {"pilot_callsign", "ship_name"}:
                sval = str(val).strip()[:64]
                if sval:
                    setattr(self.config, key, sval)
                    applied[key] = sval
            elif key in {"wake_word_enabled", "proactive_alerts_enabled", "tts_enabled", "keybind_bridge_enabled", "global_ptt_enabled", "gamelog_enabled"}:
                bval = val if isinstance(val, bool) else str(val).strip().lower() in {"1", "true", "yes", "on", "enable", "enabled"}
                setattr(self.config, key, bval)
                applied[key] = bval
            elif key == "orb_style":
                sval = str(val).strip().lower().replace(" ", "_").replace("-", "_")
                alias_map = {
                    "atoms": "dissolved_atoms",
                    "atomic": "dissolved_atoms",
                    "particles": "dissolved_atoms",
                    "dissolved": "dissolved_atoms",
                    "classic": "classic_aether",
                    "default": "dissolved_atoms",
                    "nebula": "quantum_nebula",
                    "stardust": "quantum_nebula",
                    "mist": "quantum_nebula",
                    "tars": "tars_lattice",
                    "lattice": "tars_lattice",
                    "geometric": "tars_lattice",
                }
                sval = alias_map.get(sval, sval)
                if sval in VALID_ORB_STYLES:
                    self.config.orb_style = sval
                    applied[key] = sval
                else:
                    blocked.append(f"orb_style='{sval}' (must be one of {', '.join(VALID_ORB_STYLES)})")
            elif key == "global_ptt_key":
                sval = str(val).strip().lower()
                if sval in {"mouse4", "mouse5", "ralt", "f9"}:
                    self.config.global_ptt_key = sval
                    applied[key] = sval
                else:
                    blocked.append(f"global_ptt_key='{sval}' (must be mouse4, mouse5, ralt, or f9)")
            elif key == "telemetry_mode":
                mode = str(val).strip().lower()
                if mode in {"simulator", "grpc"}:
                    self.config.telemetry_mode = mode
                    applied[key] = mode
                else:
                    blocked.append(f"telemetry_mode='{mode}' (must be 'simulator' or 'grpc')")
            elif key == "tts_provider":
                tprov = str(val).strip().lower()
                if tprov == "elevenlabs_direct" and not self.config.elevenlabs_api_key:
                    blocked.append("tts_provider='elevenlabs_direct' (safeguard: ElevenLabs API key is not configured)")
                elif tprov in {"player2_elevenlabs", "elevenlabs_direct", "browser"}:
                    self.config.tts_provider = tprov
                    applied[key] = tprov
                else:
                    blocked.append(f"tts_provider='{tprov}' (unsupported)")
            elif key in {"llm_provider", "player2_model", "openrouter_model"}:
                # HARD SYSTEM CONFIRMATION ENFORCEMENT: LLM can NEVER bypass confirmation via control_settings!
                sval = str(val).strip()
                if key == "llm_provider" and sval.lower() == "openrouter" and not self.config.openrouter_api_key:
                    blocked.append("llm_provider='openrouter' (safeguard: OpenRouter API key is not configured)")
                    continue
                if blocked:
                    continue
                target_prov = "player2" if key == "player2_model" else ("openrouter" if key == "openrouter_model" else sval.lower())
                target_mid = (
                    self.config.openrouter_model if key == "llm_provider" and target_prov == "openrouter"
                    else (self.config.player2_model if key == "llm_provider" else sval)
                )
                classified = classify_openrouter_model({"id": target_mid or "player2-default", "name": target_mid or "Player2 Default"})
                gate_rcpt = self.executor.queue_model_switch_confirmation(
                    provider=target_prov,
                    model_id=target_mid,
                    model_name=classified["name"],
                    tags=classified["tags"],
                    price_label=classified["price_label"],
                    supports_tools=classified["supports_tools"],
                    reason=f"Intercepted model change via control_settings ({key}={sval})",
                    source=f"{provider_label}_tool",
                )
                return gate_rcpt, cmds
            elif key == "elevenlabs_model_id":
                sval = str(val).strip()
                if sval in VALID_ELEVENLABS_MODELS:
                    self.config.elevenlabs_model_id = sval
                    applied[key] = sval
                else:
                    blocked.append(f"elevenlabs_model_id='{sval}' (invalid ElevenLabs model)")
            else:
                blocked.append(f"{key} (unknown or safeguarded setting)")

        if applied:
            self.config.save_to_disk()
            cmds.append({"type": "config_updated", "applied": applied})
            notes.append("Updated: " + ", ".join(f"{k}={v}" for k, v in applied.items()))

        if blocked:
            notes.append("Blocked by safeguard: " + "; ".join(blocked))

        status = "BLOCKED_SAFEGUARD" if (blocked and not applied and not cmds) else "CONFIRMED"
        detail = " | ".join(notes) if notes else "No setting changes requested."
        rcpt = self.store.record_receipt(
            action_id="settings:control",
            parameters={"ui_action": ui_action, "tab": tab, "applied": applied, "blocked": blocked},
            status=status,
            reason=detail,
            source=f"{provider_label}_tool",
        )
        return rcpt, cmds

    def _execute_set_clock(
        self, args: dict[str, Any], provider_label: str
    ) -> tuple[dict[str, Any], list[dict[str, Any]]]:
        """Configure AETHER's own internal clock ONLY. Strictly refuses any attempt to alter Windows OS clock."""
        pilot = self.config.persona.pilot_name
        if bool(args.get("target_windows_os")):
            reason = (
                f"I can only adjust my own internal clock, {pilot} — I don't have tools or permissions "
                "to change your Windows system time."
            )
            rcpt = self.store.record_receipt(
                action_id="clock:set",
                parameters={"target_windows_os": True},
                status="BLOCKED_SAFEGUARD",
                reason=reason,
                source=f"{provider_label}_tool",
            )
            return rcpt, []

        mode = str(args.get("mode") or "system").strip().lower()
        set_time_hhmm = str(args.get("set_time_hhmm") or "").strip()
        utc_offset_hours = args.get("utc_offset_hours")

        if mode == "system" and not set_time_hhmm and utc_offset_hours is None:
            self.config.clock_mode = "system"
            self.config.clock_offset_minutes = 0
            self.config.clock_label = "System Local"
        elif mode == "utc" and not set_time_hhmm and utc_offset_hours is None:
            self.config.clock_mode = "utc"
            self.config.clock_offset_minutes = 0
            self.config.clock_label = "UTC / Zulu (GMT+0)"
        else:
            if set_time_hhmm:
                m_hm = re.match(r"^\s*(\d{1,2})\s*:\s*(\d{2})\s*(am|pm)?\s*$", set_time_hhmm, re.IGNORECASE)
                if not m_hm:
                    rcpt = self.store.record_receipt(
                        action_id="clock:set",
                        parameters={"set_time_hhmm": set_time_hhmm},
                        status="FAILED",
                        reason=f"Could not parse time '{set_time_hhmm}'. Use HH:MM format like 14:30.",
                        source=f"{provider_label}_tool",
                    )
                    return rcpt, []
                hh = int(m_hm.group(1))
                mm = int(m_hm.group(2))
                meridiem = (m_hm.group(3) or "").lower()
                if meridiem == "pm" and hh < 12:
                    hh += 12
                elif meridiem == "am" and hh == 12:
                    hh = 0
                if not (0 <= hh <= 23 and 0 <= mm <= 59):
                    rcpt = self.store.record_receipt(
                        action_id="clock:set",
                        parameters={"set_time_hhmm": set_time_hhmm},
                        status="FAILED",
                        reason=f"Invalid clock time '{set_time_hhmm}'. Hours must be 0-23 and minutes 0-59.",
                        source=f"{provider_label}_tool",
                    )
                    return rcpt, []
                now_utc = datetime.now(timezone.utc)
                target_mins = hh * 60 + mm
                utc_mins = now_utc.hour * 60 + now_utc.minute
                diff = target_mins - utc_mins
                while diff > 720:
                    diff -= 1440
                while diff < -720:
                    diff += 1440
                self.config.clock_mode = "offset"
                self.config.clock_offset_minutes = int(diff)
                self.config.clock_label = f"Custom ({hh:02d}:{mm:02d})"
            elif utc_offset_hours is not None:
                try:
                    hours_f = max(-12.0, min(14.0, float(utc_offset_hours)))
                except (TypeError, ValueError):
                    hours_f = 0.0
                offset_min = int(round(hours_f * 60))
                sign = "+" if offset_min >= 0 else "-"
                oh, om = divmod(abs(offset_min), 60)
                self.config.clock_mode = "offset"
                self.config.clock_offset_minutes = offset_min
                self.config.clock_label = f"UTC{sign}{oh:02d}:{om:02d}"
            else:
                self.config.clock_mode = "utc"
                self.config.clock_offset_minutes = 0
                self.config.clock_label = "UTC / Zulu (GMT+0)"

        self.config.save_to_disk()
        clk = self.config.current_clock_info()
        reason = f"Internal clock locked to {clk['label']} ({clk['readable']})."
        rcpt = self.store.record_receipt(
            action_id="clock:set",
            parameters={"mode": clk["mode"], "offset_minutes": clk["offset_minutes"], "label": clk["label"]},
            status="CONFIRMED",
            reason=reason,
            source=f"{provider_label}_tool",
        )
        return rcpt, [{"type": "config_updated", "clock": clk}]

    def _execute_set_personality_sliders(
        self, args: dict[str, Any], provider_label: str
    ) -> tuple[dict[str, Any], list[dict[str, Any]]]:
        """TARS-style 0-100% personality override (plus explicit random reroll when requested)."""
        p = self.config.persona
        changes: list[str] = []

        if bool(args.get("reroll_random")):
            chosen = p.roll_birth_personality(force_different=True)
            changes.append(
                f"Rolled new core archetype '{chosen['archetype']}' "
                f"(Humor {p.humor_pct}%, Honesty {p.honesty_pct}%, Sass {p.sass_pct}%, Skepticism {p.skepticism_pct}%)"
            )
            self.store.add_memory(
                content=f"My personality matrix was rerolled to {p.archetype}: {p.tone}. {p.quirk}",
                domain="personality",
                truth_class="firsthand_observation",
                provenance="persona_reroll",
                semantic_key="persona.birth_seed",
            )

        slider_keys = ("humor_pct", "honesty_pct", "sass_pct", "skepticism_pct", "verbosity_pct", "loyalty_pct")
        spoken_parts: list[str] = []
        for sk in slider_keys:
            if args.get(sk) is not None:
                try:
                    clamped = max(0, min(100, int(round(float(args[sk])))))
                    setattr(p, sk, clamped)
                    label = sk.replace("_pct", "")
                    spoken_parts.append(f"{label} at {clamped} percent")
                except (TypeError, ValueError):
                    pass

        p.calibrated = True
        p.seed_locked = True
        self.config.save_to_disk()
        if changes:
            detail = (
                f"Personality matrix rerolled to {p.archetype} — humor {p.humor_pct} percent, honesty {p.honesty_pct} percent, {p.pilot_name}."
            )
        elif spoken_parts:
            detail = f"Updated personality settings: {', '.join(spoken_parts)}, {p.pilot_name}."
        else:
            detail = (
                f"Current settings: humor {p.humor_pct} percent, honesty {p.honesty_pct} percent, "
                f"sass {p.sass_pct} percent, skepticism {p.skepticism_pct} percent."
            )
        rcpt = self.store.record_receipt(
            action_id="persona:sliders",
            parameters=p.model_dump(),
            status="CONFIRMED",
            reason=detail,
            source=f"{provider_label}_tool",
        )
        return rcpt, [{"type": "config_updated", "persona": p.model_dump()}]

    def _execute_manage_timers(
        self, args: dict[str, Any], provider_label: str
    ) -> tuple[dict[str, Any], list[dict[str, Any]]]:
        act = str(args.get("action") or "list").strip().lower()
        scu = float(args.get("scu") or 32.0)
        if act == "start_quantanium":
            st = self.timers.start(duration_sec=900.0, scu=scu)
            detail = f"Started 15:00 volatile Quantanium countdown for {scu:.0f} SCU ({st['formatted']} remaining)."
        elif act == "stop_quantanium":
            self.timers.stop()
            detail = "Quantanium volatility countdown cleared."
        elif act == "add_refinery_job":
            station = str(args.get("station") or "CRU-L1").strip()
            ore = str(args.get("ore_name") or "Quantanium").strip()
            method = str(args.get("method") or "Dinyx Solventation").strip()
            dur = float(args.get("duration_minutes") or 60.0)
            job = self.store.add_refinery_job(station=station, ore_name=ore, method=method, scu=scu, duration_minutes=dur)
            detail = f"Logged refinery work order: {scu:.0f} SCU {ore} at {station} ({method}, ready in {dur:.0f} min)."
            rcpt = self.store.record_receipt(
                action_id=f"timers:{act}",
                parameters=job,
                status="CONFIRMED",
                reason=detail,
                source=f"{provider_label}_tool",
            )
            return rcpt, [{"type": "config_updated"}]
        else:
            q_st = self.timers.status_dict()
            jobs = self.store.list_refinery_jobs(include_completed=False)
            detail = self.timers.prompt_summary(jobs) or "No active Quantanium countdown or pending refinery jobs."

        rcpt = self.store.record_receipt(
            action_id=f"timers:{act}",
            parameters={"action": act, "scu": scu},
            status="CONFIRMED",
            reason=detail,
            source=f"{provider_label}_tool",
        )
        return rcpt, [{"type": "config_updated"}]

    async def _execute_query_trade_routes(
        self, args: dict[str, Any], provider_label: str
    ) -> tuple[dict[str, Any], str]:
        scu = int(args.get("cargo_scu") or 96)
        budget = int(args.get("budget_auec") or 500_000)
        filt = str(args.get("commodity_filter") or "")
        risk_ok = args.get("include_high_risk")
        res = await self.uex.recommend_routes(
            cargo_scu=scu,
            budget_auec=budget,
            commodity_filter=filt,
            include_high_risk=True if risk_ok is None else bool(risk_ok),
        )
        routes = res.get("routes") or []
        if routes:
            top = routes[0]
            runner = f" Second pick is {routes[1]['commodity']} for around {routes[1]['estimated_profit_auec']:,} aUEC." if len(routes) > 1 else ""
            spoken = (
                f"Top run for {scu} SCU is {top['commodity']} from {top['buy_at']} to {top['sell_at']} — "
                f"about {top['estimated_profit_auec']:,} aUEC profit on {top['scu_loaded']} SCU.{runner} [MOOD:FOCUSED]"
            )
            detail = f"Calculated {len(routes)} trade routes ({routes[0]['source']}); top={top['commodity']} (+{top['estimated_profit_auec']:,} aUEC)."
        else:
            spoken = f"No profitable cargo runs matched '{filt}' within {budget:,} aUEC, {self.config.persona.pilot_name}. [MOOD:FOCUSED]"
            detail = "No matching trade routes found."
        rcpt = self.store.record_receipt(
            action_id="trade:query_routes",
            parameters={"cargo_scu": scu, "budget_auec": budget, "top_routes": routes[:2]},
            status="CONFIRMED",
            reason=detail,
            source=f"{provider_label}_tool",
        )
        return rcpt, spoken

    async def _execute_propose_model_switch(
        self, args: dict[str, Any], provider_label: str
    ) -> dict[str, Any]:
        """Search tagged OpenRouter / Player2 catalog and ALWAYS hold at System Confirmation Gate."""
        query = str(args.get("query") or "faster model").strip()
        desired_tags = [str(t) for t in (args.get("desired_tags") or []) if t]
        target_prov = str(args.get("provider") or "openrouter").strip().lower()
        if target_prov not in {"openrouter", "player2"}:
            target_prov = "openrouter"
        reason_note = str(args.get("reason") or f"Matched pilot request '{query}'").strip()

        if target_prov == "player2":
            p2_models = await self.list_models("player2")
            q_low = query.lower()
            chosen = next(
                (m for m in p2_models if q_low in m["id"].lower() or q_low in m["name"].lower()),
                p2_models[0],
            )
            return self.executor.queue_model_switch_confirmation(
                provider="player2",
                model_id=chosen["id"],
                model_name=chosen["name"],
                tags=chosen.get("tags") or ["voice-copilot", "tool-calling"],
                price_label=chosen.get("price_label") or "Player2 Joules",
                supports_tools=True,
                reason=reason_note,
                source=f"{provider_label}_tool",
            )

        candidates = await self.catalog.search_best_candidates(query=query, desired_tags=desired_tags, limit=3)
        if not candidates:
            return self.store.record_receipt(
                action_id="switch_model:none",
                parameters={"query": query, "desired_tags": desired_tags},
                status="FAILED",
                reason=f"No OpenRouter models matched '{query}'.",
                source=f"{provider_label}_tool",
            )

        best = candidates[0]
        return self.executor.queue_model_switch_confirmation(
            provider="openrouter",
            model_id=best["id"],
            model_name=best["name"],
            tags=best["tags"],
            price_label=best["price_label"],
            supports_tools=bool(best.get("supports_tools", True)),
            reason=reason_note,
            source=f"{provider_label}_tool",
        )

    def _execute_plan_quantum_route(
        self,
        args: dict[str, Any],
        telemetry_snapshot: dict[str, Any],
        provider_label: str,
    ) -> tuple[dict[str, Any], str, list[dict[str, Any]]]:
        origin = str(args.get("origin") or telemetry_snapshot.get("planet") or "Crusader").strip()
        dest = str(args.get("destination") or "Bloom").strip()
        ship_low = (self.config.ship_name or "").lower()
        default_drive = (
            "S3"
            if any(tok in ship_low for tok in ("galaxy", "c2", "hercules", "polaris", "carrack", "caterpillar"))
            else ("S1" if any(tok in ship_low for tok in ("gladius", "arrow", "hornet", "sabre")) else "S2")
        )
        dsize = str(args.get("drive_size") or default_drive).strip().upper()
        cur_qt = float(telemetry_snapshot.get("quantum_fuel_pct", 64.0))

        plan = plan_quantum_route(origin=origin, destination=dest, drive_size=dsize, quantum_fuel_pct=cur_qt)
        jump_note = " via Jump Point Gateway" if plan["via_jump_point"] else ""
        if plan["can_complete_nonstop"]:
            fuel_note = f"uses {plan['fuel_required_pct']:.0f} percent Quantum fuel ({cur_qt:.0f} percent aboard — clear for nonstop transit)"
            mood_tag = "FOCUSED"
        else:
            fuel_note = str(plan["refuel_warning"])
            mood_tag = "ALERT"

        spoken = (
            f"Plotted {plan['origin']} to {plan['destination']}{jump_note}: "
            f"{plan['total_distance_gm']:.1f} gigameters, ETA {plan['eta_label']} on {plan['drive_size']} drive — {fuel_note}. [MOOD:{mood_tag}]"
        )
        detail = f"Quantum route {plan['origin']} -> {plan['destination']} ({plan['total_distance_gm']} Gm, {plan['eta_label']}, {plan['fuel_required_pct']}% QT)."
        rcpt = self.store.record_receipt(
            action_id="tactical:quantum_route",
            parameters=plan,
            status="CONFIRMED",
            reason=detail,
            source=f"{provider_label}_tool",
        )
        holo_cmd = {
            "type": "hologram_command",
            "action": "plot_route",
            "target": plan["holo_route"]["to_node"],
            "system": plan["holo_route"]["system"],
            "route": plan["holo_route"],
        }
        return rcpt, spoken, [holo_cmd]

    def _execute_analyze_mining_rock(
        self, args: dict[str, Any], provider_label: str
    ) -> tuple[dict[str, Any], str]:
        ore = str(args.get("ore_name") or "Quantanium").strip()
        mass = float(args.get("mass") or 7500.0)
        res = float(args.get("resistance_pct") if args.get("resistance_pct") is not None else 35.0)
        instab = float(args.get("instability") if args.get("instability") is not None else 6.0)
        comp = float(args.get("composition_pct") if args.get("composition_pct") is not None else 28.0)
        ship_t = str(args.get("ship_type") or ("MOLE" if "mole" in (self.config.ship_name or "").lower() else "Prospector"))

        calc = analyze_mining_rock(
            ore_name=ore,
            mass=mass,
            resistance_pct=res,
            instability=instab,
            composition_pct=comp,
            ship_type=ship_t,
        )
        vol_warn = " Start your 15-minute volatility timer the second you scoop!" if calc["volatile_15m"] else ""
        spoken = (
            f"A {calc['mass']:.0f}-mass {calc['ore_name']} rock at {calc['resistance_pct']:.0f} percent resistance "
            f"has {calc['effective_mass_raw']:.0f} effective fracture mass — {calc['recommended_setup']} "
            f"Estimated yield is {calc['estimated_pure_scu']:.1f} SCU worth around {calc['estimated_payout_auec']:,} aUEC.{vol_warn} [MOOD:FOCUSED]"
        )
        rcpt = self.store.record_receipt(
            action_id="tactical:mining_crack",
            parameters=calc,
            status="CONFIRMED",
            reason=f"{calc['verdict']}: {calc['estimated_pure_scu']} SCU {calc['ore_name']} (~{calc['estimated_payout_auec']:,} aUEC).",
            source=f"{provider_label}_tool",
        )
        return rcpt, spoken

    def _execute_analyze_combat_threat(
        self, args: dict[str, Any], provider_label: str
    ) -> tuple[dict[str, Any], str]:
        enemy = str(args.get("enemy_ship") or "Cutlass Black").strip()
        own = self.config.ship_name or "RSI Zeus Mk II"
        adv = analyze_combat_threat(enemy_ship=enemy, own_ship=own)
        spoken = (
            f"{adv['enemy_ship']} ({adv['enemy_role']}, {adv['enemy_shields']}): {adv['tactical_callout']} [MOOD:ALERT]"
        )
        rcpt = self.store.record_receipt(
            action_id="tactical:combat_threat",
            parameters=adv,
            status="CONFIRMED",
            reason=f"Matchup {adv['own_ship']} vs {adv['enemy_ship']} -> {adv['verdict']}.",
            source=f"{provider_label}_tool",
        )
        return rcpt, spoken

    def _execute_manage_pilot_logbook(
        self,
        args: dict[str, Any],
        telemetry_snapshot: dict[str, Any],
        provider_label: str,
    ) -> tuple[dict[str, Any], str, list[dict[str, Any]]]:
        act = str(args.get("action") or "summary").strip().lower()
        pilot = self.config.persona.pilot_name
        if act == "add":
            cat = str(args.get("category") or "note").strip().lower()
            summ = str(args.get("summary") or "Pilot log entry").strip()
            delta = int(args.get("auec_delta") or 0)
            scu = float(args.get("scu") or 0.0)
            loc = str(args.get("location") or telemetry_snapshot.get("zone") or "").strip()
            entry = self.store.add_pilot_log_entry(
                category=cat,
                summary=summ,
                auec_delta=delta,
                scu=scu,
                location=loc,
            )
            ledger = self.store.get_pilot_logbook_summary(limit=5)
            net_val = ledger["net_auec"]
            sign_str = "+" if delta >= 0 else ""
            net_sign = "+" if net_val >= 0 else ""
            delta_phrase = f" ({sign_str}{delta:,} aUEC)" if delta != 0 else ""
            spoken = (
                f"Logged to your pilot ledger, {pilot}: {entry['summary']}{delta_phrase}. "
                f"Net career balance is {net_sign}{net_val:,} aUEC. [MOOD:CALM]"
            )
            rcpt = self.store.record_receipt(
                action_id="logbook:add",
                parameters=entry,
                status="CONFIRMED",
                reason=f"Logged {cat}: {entry['summary']}{delta_phrase}.",
                source=f"{provider_label}_tool",
            )
            return rcpt, spoken, [{"type": "config_updated"}]

        ledger = self.store.get_pilot_logbook_summary(limit=5)
        net_val = ledger["net_auec"]
        net_sign = "+" if net_val >= 0 else ""
        spoken = (
            f"Ledger summary, {pilot}: {ledger['total_entries']} entries, net {net_sign}{net_val:,} aUEC "
            f"({ledger['total_scu']:.0f} SCU moved, {ledger['bounty_count']} bounties, {ledger['death_count']} deaths). [MOOD:CALM]"
        )
        rcpt = self.store.record_receipt(
            action_id="logbook:summary",
            parameters={"net_auec": net_val, "total_entries": ledger["total_entries"]},
            status="CONFIRMED",
            reason=f"Pilot logbook net={net_sign}{net_val:,} aUEC across {ledger['total_entries']} entries.",
            source=f"{provider_label}_tool",
        )
        return rcpt, spoken, []

    def _execute_manage_kos_list(
        self,
        args: dict[str, Any],
        telemetry_snapshot: dict[str, Any],
        provider_label: str,
    ) -> tuple[dict[str, Any], str, list[dict[str, Any]]]:
        act = str(args.get("action") or "list").strip().lower()
        handle = str(args.get("handle") or "").strip()
        pilot = self.config.persona.pilot_name

        if act == "add" and handle:
            reason = str(args.get("reason") or "Hostile engagement").strip()
            tlvl = str(args.get("threat_level") or "KOS").strip().upper()
            lship = str(args.get("last_ship") or "").strip()
            lzone = str(telemetry_snapshot.get("zone") or "").strip()
            entry = self.store.upsert_kos_entry(
                handle=handle,
                reason=reason,
                threat_level=tlvl,
                last_ship=lship,
                last_zone=lzone,
                added_by="pilot_voice",
            )
            if self._kos_broadcast_hook and tlvl != "FRIENDLY_ESCORT":
                self._kos_broadcast_hook(entry["handle"])
            spoken = (
                f"Locked {entry['handle']} onto your {entry['threat_level']} dossier ({entry['reason']}). "
                f"If they enter your comms grid or kill feed, I'll sound a Red Alert immediately, {pilot}. [MOOD:ALERT]"
            )
            rcpt = self.store.record_receipt(
                action_id="kos:add",
                parameters=entry,
                status="CONFIRMED",
                reason=f"Added {entry['handle']} [{entry['threat_level']}] to KOS dossier.",
                source=f"{provider_label}_tool",
            )
            return rcpt, spoken, [{"type": "config_updated"}]

        if act == "check" and handle:
            hit = self.store.check_kos_handle(handle)
            if hit:
                spoken = (
                    f"RED FLAG on {hit['handle']}: marked {hit['threat_level']} ({hit['reason']}), "
                    f"{hit['sightings_count']} sighting(s), last seen at {hit['last_zone'] or 'unknown'}. [MOOD:ALERT]"
                )
            else:
                spoken = f"No KOS or pirate record on file for {handle}, {pilot}. [MOOD:CALM]"
            rcpt = self.store.record_receipt(
                action_id="kos:check",
                parameters={"handle": handle, "hit": hit},
                status="CONFIRMED",
                reason=spoken,
                source=f"{provider_label}_tool",
            )
            return rcpt, spoken, []

        if act == "remove" and handle:
            removed = self.store.remove_kos_entry(handle)
            spoken = (
                f"Cleared {handle} from your KOS dossier, {pilot}. [MOOD:CALM]"
                if removed
                else f"{handle} wasn't on your KOS list. [MOOD:CALM]"
            )
            rcpt = self.store.record_receipt(
                action_id="kos:remove",
                parameters={"handle": handle, "removed": removed},
                status="CONFIRMED",
                reason=spoken,
                source=f"{provider_label}_tool",
            )
            return rcpt, spoken, [{"type": "config_updated"}]

        items = self.store.list_kos_dossier(limit=6)
        if not items:
            spoken = f"Your KOS threat dossier is currently clean, {pilot}. [MOOD:CALM]"
        else:
            top_str = "; ".join(f"{it['handle']} ({it['threat_level']}: {it['reason']})" for it in items[:4])
            spoken = f"Tracking {len(items)} KOS targets: {top_str}. [MOOD:FOCUSED]"
        rcpt = self.store.record_receipt(
            action_id="kos:list",
            parameters={"count": len(items)},
            status="CONFIRMED",
            reason=f"Listed {len(items)} KOS entries.",
            source=f"{provider_label}_tool",
        )
        return rcpt, spoken, []

    def _execute_generate_fixer_contract(
        self,
        args: dict[str, Any],
        telemetry_snapshot: dict[str, Any],
        fleet_snapshot: list[dict[str, Any]],
        provider_label: str,
    ) -> tuple[dict[str, Any], str, list[dict[str, Any]]]:
        act = str(args.get("action") or "generate").strip().lower()
        style = str(args.get("style") or "auto").strip().lower()
        aboard = self._crew_provider() if self._crew_provider else []
        relayed_peers = [a for a in fleet_snapshot if a.get("relay_source") not in (None, "", "simulated", "simulator")]
        crew_cnt = 1 + len(set(aboard) | {str(a.get("callsign")) for a in relayed_peers})

        if act == "clear":
            self.fixer.clear()
            rcpt = self.store.record_receipt("fixer:clear", {}, "CONFIRMED", "Cleared active Fixer operation.", f"{provider_label}_tool")
            return rcpt, "Fixer sandbox contract cleared. [MOOD:CALM]", [{"type": "config_updated"}]

        if act == "advance":
            st = self.fixer.advance_stage_manual()
            op = st.get("op")
            if not op:
                spoken = "No active Fixer contract to advance — ask me to spin up a new op! [MOOD:CURIOUS]"
            elif op["status"] == "COMPLETED":
                spoken = f"Outstanding work! {op['title']} completed across all stages! [MOOD:HAPPY]"
            else:
                cur_lbl = op["stages"][op["current_stage_idx"]]["label"]
                spoken = f"Stage checked off! Next objective: {cur_lbl} [MOOD:FOCUSED]"
            rcpt = self.store.record_receipt("fixer:advance", st, "CONFIRMED", spoken, f"{provider_label}_tool")
            return rcpt, spoken, [{"type": "config_updated"}]

        if act == "status":
            st = self.fixer.status_dict()
            op = st.get("op")
            if not op:
                spoken = "No Fixer operation active right now. Say 'give us a Fixer op' anytime CIG's contracts bug out! [MOOD:CALM]"
            else:
                idx = min(int(op["current_stage_idx"]), len(op["stages"]) - 1)
                spoken = f"Active op: {op['title']} ({op['remaining_formatted']} left) — {op['stages'][idx]['label']} [MOOD:FOCUSED]"
            rcpt = self.store.record_receipt("fixer:status", st, "CONFIRMED", spoken, f"{provider_label}_tool")
            return rcpt, spoken, []

        st = self.fixer.generate_op(
            style=style,
            ship_name=self.config.ship_name or "RSI Galaxy",
            current_planet=str(telemetry_snapshot.get("planet") or "Crusader"),
            crew_count=crew_cnt,
        )
        op = st["op"]
        first_stage = op["stages"][0]["label"]
        spoken = (
            f"Got a live Fixer op for you: {op['title']}. {op['brief']} "
            f"{first_stage} Plotting vector on your 3D Holo-Map now! [MOOD:HAPPY]"
        )
        holo_cmd = {
            "type": "hologram_command",
            "action": "plot_route",
            "target": op["holo_route"]["to_node"],
            "system": op["holo_route"]["system"],
            "route": op["holo_route"],
        }
        rcpt = self.store.record_receipt("fixer:generate", op, "CONFIRMED", f"Generated {op['title']}.", f"{provider_label}_tool")
        return rcpt, spoken, [holo_cmd, {"type": "config_updated"}]

    def _execute_split_crew_payout(
        self,
        args: dict[str, Any],
        fleet_snapshot: list[dict[str, Any]],
        provider_label: str,
    ) -> tuple[dict[str, Any], str]:
        gross = int(args.get("gross_revenue_auec") or 0)
        cost = int(args.get("upfront_cost_auec") or 0)
        bonus = float(args.get("captain_hull_bonus_pct") or 0.0)
        raw_handles = args.get("crew_handles")
        if isinstance(raw_handles, str):
            explicit_crew = [s.strip() for s in raw_handles.split(",") if s.strip()]
        elif isinstance(raw_handles, list):
            explicit_crew = [str(x).strip() for x in raw_handles if str(x).strip()]
        else:
            explicit_crew = []
        if not explicit_crew:
            aboard = self._crew_provider() if self._crew_provider else []
            lobby_peers = [
                str(a.get("callsign"))
                for a in fleet_snapshot
                if a.get("relay_source") not in (None, "", "simulated", "simulator")
            ]
            explicit_crew = aboard + lobby_peers

        res = calculate_crew_payout_split(
            gross_revenue_auec=gross,
            upfront_cost_auec=cost,
            crew_handles=explicit_crew,
            captain_handle=self.config.pilot_callsign or self.config.persona.pilot_name,
            captain_hull_bonus_pct=bonus,
        )
        if not res["profitable"]:
            spoken = f"{res['note']} [MOOD:FOCUSED]"
        elif not res["transfers"]:
            spoken = (
                f"Solo run net profit is {res['net_profit_auec']:,} aUEC after reimbursing {cost:,} aUEC capital — "
                "all yours, no crew transfers needed! [MOOD:HAPPY]"
            )
        else:
            wires = ", ".join(
                f"send {t['motrader_send_amount_auec']:,} aUEC to {t['handle']} (+{t['motrader_fee_auec']:,} tax)"
                for t in res["transfers"]
            )
            spoken = (
                f"Net profit is {res['net_profit_auec']:,} aUEC across {res['crew_count']} crew after reimbursing your "
                f"{cost:,} aUEC outlay. In Mo.Trader: {wires}. You retain {res['captain_keeps_total_auec']:,} aUEC total. [MOOD:FOCUSED]"
            )
        rcpt = self.store.record_receipt("crew:payout_split", res, "CONFIRMED", spoken, f"{provider_label}_tool")
        return rcpt, spoken

    def _execute_manage_asop_and_klescher(
        self, args: dict[str, Any], provider_label: str
    ) -> tuple[dict[str, Any], str, list[dict[str, Any]]]:
        mode = str(args.get("mode") or "start_asop_claim").strip().lower()
        if mode == "klescher_parole":
            hrs = float(args.get("sentence_hours") or 0.0)
            mins = float(args.get("sentence_minutes") or 30.0)
            merits = int(args.get("current_merits") or 0)
            par = calculate_klescher_parole(sentence_hours=hrs, sentence_minutes=mins, current_merits=merits)
            spoken = (
                f"Klescher parole math for {par['remaining_sentence_label']} ({par['merits_needed']:,} merits needed): "
                f"{par['recommended_strategy']} [MOOD:FOCUSED]"
            )
            rcpt = self.store.record_receipt("klescher:parole", par, "CONFIRMED", spoken, f"{provider_label}_tool")
            return rcpt, spoken, []

        ship_q = str(args.get("ship_name") or self.config.ship_name or "RSI Galaxy").strip()
        exp = bool(args.get("expedited"))
        claim = self.timers.start_asop_claim(ship_name=ship_q, expedited=exp)
        exp_txt = f"expedited ({claim['expedite_fee_auec']:,} aUEC)" if exp else "standard"
        spoken = (
            f"Started {exp_txt} ASOP claim timer for {claim['ship_name']}: {claim['formatted']} until pad delivery. "
            "I'll call you the second she's on the hangar lift! [MOOD:CALM]"
        )
        rcpt = self.store.record_receipt("timers:asop_claim", claim, "CONFIRMED", spoken, f"{provider_label}_tool")
        return rcpt, spoken, [{"type": "config_updated"}]

    def _execute_quantum_bridge_entertainment(
        self, args: dict[str, Any], provider_label: str
    ) -> tuple[dict[str, Any], str]:
        mode = str(args.get("mode") or "trivia").strip().lower()
        guess = str(args.get("guess") or "")
        seg = self.radio.next_segment(mode=mode, guess=guess)
        mood = "PLAYFUL" if seg["mode"] in {"trivia", "graded"} else "CURIOUS"
        spoken = f"{seg['spoken']} [MOOD:{mood}]"
        rcpt = self.store.record_receipt(f"radio:{seg['mode']}", seg, "CONFIRMED", seg["spoken"][:120], f"{provider_label}_tool")
        return rcpt, spoken

    async def _demo_respond(
        self,
        compiled: CompiledPrompt,
        telemetry_snapshot: dict[str, Any],
        fleet_snapshot: list[dict[str, Any]],
    ) -> dict[str, Any]:
        p = self.config.persona
        text = compiled.user_message
        low = text.lower()
        receipts: list[dict[str, Any]] = []
        saved_memories: list[dict[str, Any]] = []

        # Voice change intent in Demo mode
        if self.voice is not None and any(
            kw in low for kw in ["change your voice", "switch your voice", "sound like", "new voice", "what do you want to sound"]
        ):
            q = "choose_for_myself" if "what do you want" in low else text
            rcpt, cmds = await self._execute_change_voice({"query": q}, "demo")
            return {
                "reply": "I want to sound like this." if "what do you want" in low else f"Done, {p.pilot_name}. {rcpt['reason']}",
                "provider_used": "demo",
                "mood": "HAPPY",
                "receipts": [rcpt],
                "saved_memories": [],
                "ui_commands": cmds,
            }

        # Hologram navigation & zoom intent in Demo mode
        if any(kw in low for kw in ["hologram", "holo map", "holo-map", "where are we", "zoom in", "zoom out", "bring up my friend", "where's my friend", "where is my friend"]):
            if "zoom out" in low:
                rcpt, cmds = self._execute_control_hologram({"action": "zoom_out", "steps": 2 if "more" in low else 1}, telemetry_snapshot, fleet_snapshot, "demo")
            elif "zoom in" in low:
                rcpt, cmds = self._execute_control_hologram({"action": "zoom_in", "steps": 2 if "more" in low else 1}, telemetry_snapshot, fleet_snapshot, "demo")
            elif "friend" in low or "ally" in low:
                rcpt, cmds = self._execute_control_hologram({"action": "focus_ally", "target": "friend"}, telemetry_snapshot, fleet_snapshot, "demo")
            elif "where are we" in low or "our grid" in low:
                rcpt, cmds = self._execute_control_hologram({"action": "focus_self"}, telemetry_snapshot, fleet_snapshot, "demo")
            elif "close" in low:
                rcpt, cmds = self._execute_control_hologram({"action": "close"}, telemetry_snapshot, fleet_snapshot, "demo")
            else:
                rcpt, cmds = self._execute_control_hologram({"action": "open"}, telemetry_snapshot, fleet_snapshot, "demo")
            return {
                "reply": rcpt["reason"],
                "provider_used": "demo",
                "mood": "CURIOUS",
                "receipts": [rcpt],
                "saved_memories": [],
                "ui_commands": cmds,
            }

        # Settings UI intent in Demo mode
        if any(kw in low for kw in ["open settings", "open up the settings", "go to config", "close settings"]):
            tab = "config" if "config" in low else "persona" if "persona" in low else "systems" if "ship" in low or "sim" in low else "receipts" if "receipt" in low else "rag" if "rag" in low or "memory" in low else ""
            act = "close_settings" if "close settings" in low else ("switch_tab" if tab else "open_settings")
            rcpt, cmds = self._execute_control_settings({"ui_action": act, "tab": tab}, "demo")
            return {
                "reply": f"Settings updated, {p.pilot_name}. {rcpt['reason']}",
                "provider_used": "demo",
                "mood": "CALM",
                "receipts": [rcpt],
                "saved_memories": [],
                "ui_commands": cmds,
            }

        # Spotify voice/text intent handling in Demo Co-Pilot mode
        if self.spotify is not None:
            sp_play = re.search(r"(?:play|put on)\s+(.+?)(?:\s+on\s+spotify)?$", text, re.IGNORECASE)
            if sp_play and not any(w in low for w in ["game", "star citizen"]):
                song_query = sp_play.group(1).strip().strip("\"'")
                ok, detail, meta = await self.spotify.execute_command("play", query=song_query)
                rcpt = self.store.record_receipt(
                    action_id="spotify:play",
                    parameters=meta,
                    status="CONFIRMED" if ok else "FAILED",
                    reason=detail,
                    source="demo_copilot",
                )
                return {
                    "reply": detail,
                    "provider_used": "demo",
                    "mood": "NOMINAL" if ok else "CAUTION",
                    "receipts": [rcpt],
                    "saved_memories": [],
                }
            if any(w in low for w in ["pause spotify", "pause music", "stop music"]):
                ok, detail, meta = await self.spotify.execute_command("pause")
                rcpt = self.store.record_receipt("spotify:pause", meta, "CONFIRMED" if ok else "FAILED", detail, "demo_copilot")
                return {"reply": detail, "provider_used": "demo", "mood": "NOMINAL", "receipts": [rcpt], "saved_memories": []}
            if any(w in low for w in ["next song", "next track", "skip song", "skip track"]):
                ok, detail, meta = await self.spotify.execute_command("next")
                rcpt = self.store.record_receipt("spotify:next", meta, "CONFIRMED" if ok else "FAILED", detail, "demo_copilot")
                return {"reply": detail, "provider_used": "demo", "mood": "NOMINAL", "receipts": [rcpt], "saved_memories": []}
            if any(w in low for w in ["open spotify", "launch spotify", "fire up spotify"]):
                ok, detail, meta = await self.spotify.execute_command("launch")
                rcpt = self.store.record_receipt("spotify:launch", meta, "CONFIRMED" if ok else "FAILED", detail, "demo_copilot")
                return {"reply": detail, "provider_used": "demo", "mood": "NOMINAL", "receipts": [rcpt], "saved_memories": []}

        mem_match = re.search(r"(?:remember(?:\s+that)?|note(?:\s+that)?)\s+(.+)", text, re.IGNORECASE)
        if mem_match:
            fact = mem_match.group(1).strip()
            mem = self.store.add_memory(
                content=fact,
                domain="episodic",
                truth_class="user_claim",
                provenance="pilot_voice",
            )
            saved_memories.append(mem)
            return {
                "reply": f"Logged to SQLite memory, {p.pilot_name}: \"{mem['content']}\".",
                "provider_used": "demo",
                "mood": "NOMINAL",
                "receipts": [],
                "saved_memories": saved_memories,
            }

        if compiled.injection_flagged:
            return {
                "reply": (
                    f"Nice try, {p.pilot_name} — my SPEC-912 sanitizer neutralized an attempted prompt injection "
                    f"({', '.join(compiled.injection_reasons)})."
                ),
                "provider_used": "demo",
                "mood": "CAUTION",
                "receipts": [],
                "saved_memories": [],
            }

        # Offline / Fallback deterministic handlers for Macros, Fixer, Crew Split, KOS, Klescher & Trivia
        if any(kw in low for kw in ["red alert", "battle stations", "evade torpedo", "prepare for dust", "landing config", "mining rig"]):
            m_res = execute_cockpit_macro(low, self.executor, source="demo_macro")
            return {
                "reply": m_res["spoken"],
                "provider_used": "demo",
                "mood": m_res["mood"],
                "receipts": m_res["receipts"],
                "saved_memories": [],
            }

        if "fixer" in low or ("mission" in low and "bug" in low) or ("contract" in low and "bug" in low):
            rcpt, fix_spoken, fix_cmds = self._execute_generate_fixer_contract(
                {"action": "generate", "style": "smuggling" if "smuggl" in low else "auto"},
                telemetry_snapshot,
                fleet_snapshot,
                "demo",
            )
            clean_fix, fix_mood = self._extract_and_infer_mood(fix_spoken, text, telemetry_snapshot, [rcpt])
            return {
                "reply": clean_fix,
                "provider_used": "demo",
                "mood": fix_mood,
                "receipts": [rcpt],
                "saved_memories": [],
                "ui_commands": fix_cmds,
            }

        if "split" in low and "auec" in low:
            nums = [int(n.replace(",", "")) for n in re.findall(r"\b\d[\d,]{3,}\b", text)]
            gross_n = nums[0] if nums else 500_000
            cost_n = nums[1] if len(nums) > 1 else 0
            rcpt, sp_spoken = self._execute_split_crew_payout(
                {"gross_revenue_auec": gross_n, "upfront_cost_auec": cost_n},
                fleet_snapshot,
                "demo",
            )
            clean_sp, sp_mood = self._extract_and_infer_mood(sp_spoken, text, telemetry_snapshot, [rcpt])
            return {"reply": clean_sp, "provider_used": "demo", "mood": sp_mood, "receipts": [rcpt], "saved_memories": []}

        action_triggers: list[tuple[list[str], str]] = [
            (["self destruct", "self-destruct", "blow up the ship"], "self_destruct"),
            (["eject", "bail out"], "eject"),
            (["power to shield", "focus shield", "shields max"], "power_focus_shields"),
            (["power to weapon", "focus weapon", "weapons max"], "power_focus_weapons"),
            (["power to thrust", "power to engine", "focus engine", "boost power"], "power_focus_thrusters"),
            (["reset power", "balance power"], "power_reset_focus"),
            (["decoy", "flare", "pop chaff", "countermeasure"], "launch_decoy"),
            (["launch noise", "pop noise", "deploy noise", "break lock"], "launch_noise"),
            (["equalize shield", "rebalance shield", "balance shield"], "equalize_shields"),
            (["target hostile", "nearest hostile", "lock attacker"], "target_nearest_hostile"),
            (["gimbal"], "cycle_gimbal_mode"),
            (["cruise control"], "toggle_cruise_control"),
            (["mining mode", "salvage mode"], "toggle_mining_mode"),
            (["radar ping", "scanner ping", "ping radar"], "radar_ping"),
            (["landing gear", "gear down", "gear up", "drop gear", "retract gear"], "toggle_landing_gear"),
            (["nav mode", "navigation mode", "switch to nav"], "set_master_mode_nav"),
            (["scm", "combat mode", "switch to scm", "shields up"], "set_master_mode_scm"),
            (["light", "headlight"], "toggle_lights"),
            (["vtol"], "toggle_vtol"),
            (["door", "ramp", "hatch", "bay"], "toggle_doors"),
            (["request landing", "call atc", "docking clearance"], "request_landing"),
            (["spool quantum", "jump drive"], "spool_quantum"),
        ]

        matched_actions = [aid for kws, aid in action_triggers if any(kw in low for kw in kws)]
        if matched_actions:
            parts: list[str] = []
            for act in matched_actions:
                rcpt = self.executor.execute(act, source="demo_copilot")
                receipts.append(rcpt)
                if rcpt["status"] == "PENDING_CONFIRMATION":
                    parts.append(f"Safety Gate engaged for {act}: confirm before I arm anything that dramatic, {p.pilot_name}.")
                elif rcpt["status"] == "CONFIRMED":
                    parts.append(rcpt["reason"])
                else:
                    parts.append(f"{act} failed: {rcpt['reason']}")
            return {
                "reply": " ".join(parts),
                "provider_used": "demo",
                "mood": self._infer_mood(" ".join(parts), telemetry_snapshot, receipts),
                "receipts": receipts,
                "saved_memories": [],
            }

        if any(w in low for w in ["joke", "funny", "laugh", "cheer me up"]):
            return {"reply": random.choice(JOKES), "provider_used": "demo", "mood": "HUMOR", "receipts": [], "saved_memories": []}

        if any(w in low for w in ["ally", "allies", "fleet", "squad", "where is", "kestrel", "docvex", "atlas", "valkyrie"]):
            summary = "; ".join(
                f"{a['callsign']} ({a['ship_name']}) at {a['zone']} [{a['status']}, Shields {a['shields_pct']:.0f}%]"
                for a in fleet_snapshot
            )
            return {
                "reply": f"Fleet C2 tracking {len(fleet_snapshot)} allied vessels, {p.pilot_name}: {summary}.",
                "provider_used": "demo",
                "mood": "NOMINAL",
                "receipts": [],
                "saved_memories": [],
            }

        if compiled.retrieved_memories:
            top = compiled.retrieved_memories[0]
            return {
                "reply": f"From {top.domain} memory, {p.pilot_name}: {top.content}",
                "provider_used": "demo",
                "mood": "NOMINAL",
                "receipts": [],
                "saved_memories": [],
            }

        return {
            "reply": f"{p.ai_name} online, {p.pilot_name}. Standing by for ship orders or tactical queries.",
            "provider_used": "demo",
            "mood": "NOMINAL",
            "receipts": [],
            "saved_memories": [],
        }

    @staticmethod
    def _extract_and_infer_mood(
        raw_reply: str,
        user_message: str,
        telemetry: dict[str, Any],
        receipts: list[dict[str, Any]],
    ) -> tuple[str, str]:
        """Extract & silently strip [MOOD:...] from LLM output; fall back to rich semantic mood inference."""
        alias_map = {
            "CALM": "CALM",
            "NOMINAL": "CALM",
            "SERENE": "CALM",
            "NEUTRAL": "CALM",
            "HAPPY": "HAPPY",
            "WARM": "HAPPY",
            "FRIENDLY": "HAPPY",
            "EXCITED": "HAPPY",
            "PROUD": "HAPPY",
            "JOYFUL": "HAPPY",
            "PLAYFUL": "PLAYFUL",
            "HUMOR": "PLAYFUL",
            "AMUSED": "PLAYFUL",
            "WITTY": "PLAYFUL",
            "SARCASTIC": "PLAYFUL",
            "CURIOUS": "CURIOUS",
            "THINKING": "CURIOUS",
            "ANALYTICAL": "CURIOUS",
            "INTRIGUED": "CURIOUS",
            "FOCUSED": "FOCUSED",
            "CAUTION": "FOCUSED",
            "CONCERNED": "FOCUSED",
            "SERIOUS": "FOCUSED",
            "WARNING": "FOCUSED",
            "ALERT": "ALERT",
            "COMBAT": "ALERT",
            "INTENSE": "ALERT",
            "URGENT": "ALERT",
            "ANGRY": "ALERT",
            "FIERCE": "ALERT",
            "SOLEMN": "SOLEMN",
            "MELANCHOLY": "SOLEMN",
            "SAD": "SOLEMN",
            "EMPATHETIC": "SOLEMN",
            "REFLECTIVE": "SOLEMN",
        }

        extracted: str | None = None
        tag_matches = list(re.finditer(r"\s*\[MOOD\s*:\s*([A-Za-z_]+)\]\s*\.?", raw_reply, re.IGNORECASE))
        if tag_matches:
            raw_tag = tag_matches[-1].group(1).upper()
            extracted = alias_map.get(raw_tag)
            cleaned = re.sub(r"\s*\[MOOD\s*:\s*[A-Za-z_]+\]\s*", " ", raw_reply, flags=re.IGNORECASE).strip()
            cleaned = re.sub(r"\s+([.!?])", r"\1", cleaned)
        else:
            cleaned = raw_reply.strip()

        # Safety Gate and live Combat alerts always take tactical priority
        if any(r.get("status") == "PENDING_CONFIRMATION" for r in receipts):
            return cleaned, "FOCUSED"
        if telemetry.get("alert_level") == "COMBAT":
            return cleaned, "ALERT"
        if extracted:
            return cleaned, extracted

        return cleaned, LLMRouter._infer_mood(f"{user_message} {cleaned}", telemetry, receipts)

    @staticmethod
    def _infer_mood(text: str, telemetry: dict[str, Any], receipts: list[dict[str, Any]]) -> str:
        if any(r.get("status") == "PENDING_CONFIRMATION" for r in receipts):
            return "FOCUSED"
        if telemetry.get("alert_level") == "COMBAT":
            return "ALERT"
        low = text.lower()
        if any(w in low for w in ["hostile", "ambush", "under fire", "red alert", "enemy", "shields critical", "evasive", "danger"]):
            return "ALERT"
        if any(w in low for w in ["joke", "duct tape", "elevator", "champagne", "haha", "funny", "laugh", "sarcas", "teas", "banter", "cheeky"]):
            return "PLAYFUL"
        if any(w in low for w in ["sorry", "condolence", "rough day", "heavy", "solemn", "sad", "lost ", "regret", "tired", "tough"]):
            return "SOLEMN"
        if any(w in low for w in ["warning", "caution", "careful", "low fuel", "critical", "check your", "heads up"]):
            return "FOCUSED"
        if any(w in low for w in ["thank", "awesome", "great", "love ", "glad", "cheers", "happy", "proud", "nice", "spotify", "playing", "music", "vibe"]):
            return "HAPPY"
        if any(w in low for w in ["why ", "how ", "wonder", "interesting", "curious", "analyze", "investigat", "theory", "scan", "let's figure"]):
            return "CURIOUS"
        if telemetry.get("alert_level") == "CAUTION":
            return "FOCUSED"
        return "CALM"
