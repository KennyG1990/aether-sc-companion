"""Emergent Star Citizen Gameplay, Crew Payout Splitter, Cockpit Macros & Quantum Bridge Radio.

Designed specifically so AETHER makes Star Citizen fun, structured, and rewarding even when CIG's
contract manager bugs out or you're mid-way through a 10-minute Pyro Quantum jump:
  1. `FixerSandboxManager` — Procedural multi-stage sandbox operations tied to real Star Citizen
     locations (`Game.log` auto-advances stages on arrival!).
  2. `calculate_crew_payout_split` — Multi-crew Mo.Trader (`0.5%` fee) loot & cargo payout calculator
     that reimburses upfront capital first.
  3. `COCKPIT_VOICE_MACROS` — Safe deterministic chained cockpit sequences (`red_alert`, `evade_torpedo`,
     `prepare_dustoff`, `landing_configuration`, `mining_rig_hot`).
  4. `QuantumBridgeRadio` — Interactive Star Citizen ship/tactics trivia & Galactapedia audio briefings.
"""

from __future__ import annotations

import math
import random
import time
from typing import Any
import uuid

from .actions import ActionExecutor


# === 1. AI "FIXER" PROCEDURAL SANDBOX OPERATIONS (WHEN CIG CONTRACTS BREAK) ===

_FIXER_TEMPLATES: tuple[dict[str, Any], ...] = (
    {
        "style": "smuggling",
        "title": "Operation Black-Ice Blockade Run",
        "brief": "Pick up sealed cryo-med canisters at Grim HEX, punch through the Stanton-Pyro Jump Gateway without dropping below 50% shields, and touch down at Bloom (Orbituary).",
        "stages": [
            {"target_token": "grim", "label": "Stage 1: Dock or skim Grim HEX (Yela Belt) to secure the manifest."},
            {"target_token": "pyro", "label": "Stage 2: Transit the Stanton-Pyro Jump Point Gateway."},
            {"target_token": "bloom", "label": "Stage 3: Deliver untouched cargo to Orbituary / Bloom in Pyro."},
        ],
        "holo_route": {"system": "Pyro", "from_node": "Stanton Gateway", "to_node": "Bloom", "distance_gm": 98.0, "eta_label": "10m 11s", "via_jump_point": True, "fuel_ok": True},
        "time_limit_min": 28,
        "challenge_rule": "No Master Mode SCM drops within 10 km of Jump Gate security patrols.",
    },
    {
        "style": "combat_patrol",
        "title": "Operation Nine-Tails Sweep",
        "brief": "Conduct a live weapons-free sweep from Seraphim Station through Yela's asteroid belt to Daymar orbit, clearing any hostile contacts or player pirates.",
        "stages": [
            {"target_token": "seraphim", "label": "Stage 1: Rally weapons-hot at Seraphim Station (Crusader Orbit)."},
            {"target_token": "yela", "label": "Stage 2: Sweep Yela Asteroid Ring with active Radar Pings."},
            {"target_token": "daymar", "label": "Stage 3: Conclude combat patrol in Daymar low orbit."},
        ],
        "holo_route": {"system": "Stanton", "from_node": "Crusader", "to_node": "Hurston", "distance_gm": 31.9, "eta_label": "3m 12s", "via_jump_point": False, "fuel_ok": True},
        "time_limit_min": 22,
        "challenge_rule": "Keep all four shield faces above 40% — equalize shields under fire.",
    },
    {
        "style": "dead_reckoning",
        "title": "Operation Blind-Vector Dead Reckoning",
        "brief": "Old-school spacer navigation drill: depart Hurston Everus Harbor, jump to Aberdeen, and execute a decoupled low-altitude canyon pass (<250m AGL) before returning to Lorville.",
        "stages": [
            {"target_token": "everus", "label": "Stage 1: Clear Everus Harbor armistice zone."},
            {"target_token": "aberdeen", "label": "Stage 2: Enter Aberdeen atmosphere and fly 60s decoupled low-pass."},
            {"target_token": "lorville", "label": "Stage 3: Hail Lorville ATC and set down clean."},
        ],
        "holo_route": {"system": "Stanton", "from_node": "Hurston", "to_node": "ArcCorp", "distance_gm": 38.3, "eta_label": "3m 45s", "via_jump_point": False, "fuel_ok": True},
        "time_limit_min": 20,
        "challenge_rule": "Manual touchdown without autoland!",
    },
    {
        "style": "industrial_heist",
        "title": "Operation Glaciem Deep-Core Claim",
        "brief": "Push out to Nyx's Glaciem Asteroid Ring or Lyria's belt, crack high-purity ore or salvage panels, and haul back to Levski / Area18 before pirate scouts lock your wake.",
        "stages": [
            {"target_token": "glaciem", "label": "Stage 1: Drop into Glaciem Asteroid Ring (Nyx) and ping deposits."},
            {"target_token": "delamar", "label": "Stage 2: Extract payload and burn for Delamar / Levski freeport."},
        ],
        "holo_route": {"system": "Nyx", "from_node": "Glaciem Ring", "to_node": "Delamar", "distance_gm": 11.9, "eta_label": "1m 18s", "via_jump_point": False, "fuel_ok": True},
        "time_limit_min": 30,
        "challenge_rule": "Zero mining overcharge detonations allowed.",
    },
    {
        "style": "pyro_gauntlet",
        "title": "Operation Terminus Iron-Run",
        "brief": "High-stakes Pyro gauntlet from Checkmate Station (Monox) past Pyro V's moons to Ruin Station at Terminus — maximum alertness for KOS ambushers.",
        "stages": [
            {"target_token": "monox", "label": "Stage 1: Undock from Checkmate Station (Monox) with full decoy racks."},
            {"target_token": "pyro v", "label": "Stage 2: Slingshot past Pyro V / Ignis to shake pursuit."},
            {"target_token": "terminus", "label": "Stage 3: Dock intact at Ruin Station (Terminus)."},
        ],
        "holo_route": {"system": "Pyro", "from_node": "Monox", "to_node": "Terminus", "distance_gm": 61.6, "eta_label": "5m 28s", "via_jump_point": False, "fuel_ok": True},
        "time_limit_min": 25,
        "challenge_rule": "Top off Quantum fuel at Checkmate before committing to Terminus!",
    },
)


class FixerSandboxManager:
    """Manages emergent Star Citizen sandbox operations when CIG contracts bug out."""

    def __init__(self) -> None:
        self.active_op: dict[str, Any] | None = None

    def generate_op(
        self,
        style: str = "auto",
        ship_name: str = "RSI Galaxy",
        current_planet: str = "Crusader",
        crew_count: int = 1,
    ) -> dict[str, Any]:
        s_low = (style or "auto").strip().lower()
        matched = [t for t in _FIXER_TEMPLATES if s_low != "auto" and s_low in t["style"]]
        if not matched:
            if "pyro" in current_planet.lower() or "bloom" in current_planet.lower() or "monox" in current_planet.lower():
                matched = [t for t in _FIXER_TEMPLATES if t["style"] == "pyro_gauntlet"]
            elif "nyx" in current_planet.lower() or "delamar" in current_planet.lower():
                matched = [t for t in _FIXER_TEMPLATES if t["style"] == "industrial_heist"]
            else:
                matched = list(_FIXER_TEMPLATES)

        chosen = random.choice(matched)
        now = time.time()
        crew_role_note = (
            f"Crew of {crew_count} aboard {ship_name}: man dorsal/ventral turrets during transit!"
            if crew_count > 1
            else f"Solo helm in {ship_name}: keep Power Triangle ready on F5/F7."
        )
        self.active_op = {
            "op_id": f"fix_{uuid.uuid4().hex[:6]}",
            "style": chosen["style"],
            "title": chosen["title"],
            "brief": chosen["brief"],
            "crew_note": crew_role_note,
            "challenge_rule": chosen["challenge_rule"],
            "stages": [dict(st, completed=False) for st in chosen["stages"]],
            "current_stage_idx": 0,
            "started_at": now,
            "deadline_at": now + int(chosen["time_limit_min"]) * 60,
            "status": "ACTIVE",
            "holo_route": dict(chosen["holo_route"]),
        }
        return self.status_dict()

    def advance_stage_manual(self) -> dict[str, Any]:
        if not self.active_op or self.active_op["status"] != "ACTIVE":
            return self.status_dict()
        idx = int(self.active_op["current_stage_idx"])
        stages = self.active_op["stages"]
        if idx < len(stages):
            stages[idx]["completed"] = True
            self.active_op["current_stage_idx"] = idx + 1
        if self.active_op["current_stage_idx"] >= len(stages):
            self.active_op["status"] = "COMPLETED"
        return self.status_dict()

    def check_location_progress(self, zone: str, planet: str) -> dict[str, Any] | None:
        """Auto-advance the active Fixer contract when `Game.log` detects arrival at the stage waypoint!"""
        if not self.active_op or self.active_op["status"] != "ACTIVE":
            return None
        idx = int(self.active_op["current_stage_idx"])
        stages = self.active_op["stages"]
        if idx >= len(stages):
            return None
        loc_blob = f"{zone} {planet}".lower()
        tok = str(stages[idx]["target_token"]).lower()
        if tok in loc_blob:
            stages[idx]["completed"] = True
            self.active_op["current_stage_idx"] = idx + 1
            if self.active_op["current_stage_idx"] >= len(stages):
                self.active_op["status"] = "COMPLETED"
                return {
                    "kind": "FIXER_OP_COMPLETE",
                    "title": self.active_op["title"],
                    "summary": f"Fixer Operation Complete — '{self.active_op['title']}' nailed with all stages verified!",
                }
            next_lbl = stages[self.active_op["current_stage_idx"]]["label"]
            return {
                "kind": "FIXER_STAGE_ADVANCE",
                "title": self.active_op["title"],
                "summary": f"Waypoint verified for {self.active_op['title']}! Next up: {next_lbl}",
            }
        return None

    def clear(self) -> dict[str, Any]:
        self.active_op = None
        return self.status_dict()

    def status_dict(self) -> dict[str, Any]:
        if not self.active_op:
            return {"active": False, "op": None}
        rem_sec = max(0, int(round(float(self.active_op["deadline_at"]) - time.time())))
        mm, ss = divmod(rem_sec, 60)
        return {
            "active": self.active_op["status"] == "ACTIVE",
            "op": {
                **self.active_op,
                "remaining_sec": rem_sec,
                "remaining_formatted": f"{mm:02d}:{ss:02d}",
            },
        }


# === 2. MULTI-CREW MO.TRADER (`0.5%` FEE) LOOT & PAYOUT SPLITTER ===

MOTRADER_FEE_RATE = 0.005  # Star Citizen's in-game Mo.Trader 0.5% transfer fee


def calculate_crew_payout_split(
    gross_revenue_auec: int,
    upfront_cost_auec: int = 0,
    crew_handles: list[str] | None = None,
    captain_handle: str = "Commander",
    captain_hull_bonus_pct: float = 0.0,
) -> dict[str, Any]:
    """Calculate exact Star Citizen multi-crew payouts, reimbursing upfront capital first + 0.5% Mo.Trader tax."""
    gross = max(0, int(gross_revenue_auec))
    cost = max(0, int(upfront_cost_auec))
    net_profit = gross - cost

    dedup_crew: list[str] = []
    cap_clean = (captain_handle or "Commander").strip()
    seen = {cap_clean.lower()}
    for h in crew_handles or []:
        hc = str(h or "").strip()
        if hc and hc.lower() not in seen:
            seen.add(hc.lower())
            dedup_crew.append(hc)

    total_members = 1 + len(dedup_crew)
    if net_profit <= 0:
        return {
            "gross_revenue_auec": gross,
            "upfront_cost_auec": cost,
            "net_profit_auec": net_profit,
            "crew_count": total_members,
            "profitable": False,
            "captain_keeps_total_auec": gross,
            "transfers": [],
            "note": "Haul did not clear upfront capital — reimburse captain's principal first; zero crew profit to split.",
        }

    bonus_frac = max(0.0, min(0.50, float(captain_hull_bonus_pct) / 100.0)) if dedup_crew else 0.0
    captain_bonus_pool = int(round(net_profit * bonus_frac))
    distributable = net_profit - captain_bonus_pool
    equal_share = distributable // total_members

    transfers: list[dict[str, Any]] = []
    total_sent_from_wallet = 0
    for member in dedup_crew:
        # In Star Citizen Mo.Trader, sending X deducts X + ceil(X * 0.005) from the sender!
        # To avoid eating into the captain's share, wire `net_wire` such that `net_wire + fee <= equal_share`.
        net_wire = int(math.floor(equal_share / (1.0 + MOTRADER_FEE_RATE)))
        fee = int(math.ceil(net_wire * MOTRADER_FEE_RATE))
        wallet_cost = net_wire + fee
        total_sent_from_wallet += wallet_cost
        transfers.append(
            {
                "handle": member,
                "gross_share_auec": equal_share,
                "motrader_send_amount_auec": net_wire,
                "motrader_fee_auec": fee,
                "total_wallet_deduction_auec": wallet_cost,
            }
        )

    captain_final = gross - total_sent_from_wallet
    return {
        "gross_revenue_auec": gross,
        "upfront_cost_auec": cost,
        "net_profit_auec": net_profit,
        "crew_count": total_members,
        "profitable": True,
        "captain_handle": cap_clean,
        "captain_reimbursed_cost_auec": cost,
        "captain_net_profit_auec": captain_final - cost,
        "captain_keeps_total_auec": captain_final,
        "each_crew_net_auec": transfers[0]["motrader_send_amount_auec"] if transfers else net_profit,
        "transfers": transfers,
    }


# === 3. CHAINED SAFE COCKPIT VOICE MACROS ===

COCKPIT_VOICE_MACROS: dict[str, dict[str, Any]] = {
    "red_alert": {
        "id": "red_alert",
        "label": "Red Alert / Battle Stations",
        "actions": ["set_master_mode_scm", "power_focus_shields", "equalize_shields", "target_nearest_hostile"],
        "mood": "ALERT",
        "spoken": "Red Alert! Switched to SCM, full capacitor to shields, quadrants equalized, locking nearest hostile!",
    },
    "evade_torpedo": {
        "id": "evade_torpedo",
        "label": "Break Lock & Evade Torpedoes",
        "actions": ["launch_decoy", "launch_noise", "set_master_mode_nav", "power_focus_thrusters"],
        "mood": "ALERT",
        "spoken": "Dumping decoy flare and chaff noise — switching to NAV with full power to thrusters! Burn orthogonal!",
    },
    "prepare_dustoff": {
        "id": "prepare_dustoff",
        "label": "Hot Dust-Off Launch",
        "actions": ["set_master_mode_scm", "power_focus_thrusters", "toggle_landing_gear"],
        "mood": "FOCUSED",
        "spoken": "Dust-off checklist complete: SCM hot, thrusters boosted, gear retracting.",
    },
    "landing_configuration": {
        "id": "landing_configuration",
        "label": "ATC Approach & Landing Config",
        "actions": ["set_master_mode_scm", "request_landing", "toggle_landing_gear", "toggle_lights"],
        "mood": "CALM",
        "spoken": "Approach configured: dropped to SCM, hailed local ATC, landing gear down, exterior spots on.",
    },
    "mining_rig_hot": {
        "id": "mining_rig_hot",
        "label": "Industrial Mining / Salvage Rig",
        "actions": ["set_master_mode_scm", "toggle_mining_mode", "radar_ping"],
        "mood": "CURIOUS",
        "spoken": "Mining rig hot — SCM shields active, laser operator mode engaged, firing 360 scanner ping.",
    },
}


def resolve_macro_id(query: str) -> str:
    low = (query or "").strip().lower().replace("-", "_").replace(" ", "_")
    if low in COCKPIT_VOICE_MACROS:
        return low
    if any(k in low for k in ("torpedo", "evade", "break", "escape", "run")):
        return "evade_torpedo"
    if any(k in low for k in ("dust", "takeoff", "launch", "depart")):
        return "prepare_dustoff"
    if any(k in low for k in ("land", "approach", "touchdown", "dock")):
        return "landing_configuration"
    if any(k in low for k in ("mine", "mining", "salvage")):
        return "mining_rig_hot"
    return "red_alert"


def execute_cockpit_macro(macro_query: str, executor: ActionExecutor, source: str = "voice_macro") -> dict[str, Any]:
    macro_id = resolve_macro_id(macro_query)
    spec = COCKPIT_VOICE_MACROS[macro_id]
    step_receipts: list[dict[str, Any]] = []
    for aid in spec["actions"]:
        rcpt = executor.execute(aid, source=source)
        step_receipts.append(rcpt)
    return {
        "macro_id": macro_id,
        "label": spec["label"],
        "mood": spec["mood"],
        "spoken": spec["spoken"],
        "receipts": step_receipts,
    }


# === 4. QUANTUM TUNNEL BRIDGE RADIO (TRIVIA & LORE AUDIO BRIEFINGS) ===

_SC_TRIVIA_DECK: tuple[dict[str, str], ...] = (
    {
        "question": "Quantum Trivia: Once raw Quantanium is scooped into your Prospector or MOLE saddlebags, how many minutes do you have before volatile cargo detonation?",
        "answer": "15 minutes (900 seconds).",
        "keywords": "15,fifteen,900",
    },
    {
        "question": "Quantum Trivia: Which Drake medium fighter variant carries a Quantum Enforcement Device capable of dampening Quantum drives within roughly 2 kilometers?",
        "answer": "The Drake Cutlass Blue (alongside RSI Mantis and Scorpius Antares).",
        "keywords": "cutlass blue,blue,mantis,antares",
    },
    {
        "question": "Quantum Trivia: What mining gadget attaches directly to a boulder in Star Citizen to slash rock resistance by 50 percent?",
        "answer": "The Sabir mining gadget.",
        "keywords": "sabir",
    },
    {
        "question": "Quantum Trivia: Name the outlaw station tucked inside Terminus's orbit at the far outer edge of the Pyro system.",
        "answer": "Ruin Station (controlled by Rough & Ready / outlaw factions).",
        "keywords": "ruin",
    },
    {
        "question": "Quantum Trivia: Which refinery method in Star Citizen takes the longest processing time per SCU, yet delivers the maximum ~95 percent pure ore yield?",
        "answer": "Dinyx Solventation.",
        "keywords": "dinyx",
    },
)

_SC_LORE_BRIEFINGS: tuple[dict[str, str], ...] = (
    {
        "topic": "Pyro Gang Politics",
        "briefing": "Bridge Lore Briefing: Pyro burned out its mining corporations centuries ago after flare storms stripped orbital infrastructure. Today, Rough & Ready holds the fuel chokepoints at Checkmate and Ruin Station, while Citizens for Prosperity and the Headhunters wage constant turf wars across Bloom and Monox.",
    },
    {
        "topic": "RSI Perseus & Naval Line",
        "briefing": "Bridge Lore Briefing: Before energy shields existed, Roberts Space Industries built the Perseus patrol gunship in 2528 to shred blockade runners with twin dual-Size-7 ballistic turrets. Even in 2956, sub-capital hulls respect its armor-piercing broadside.",
    },
    {
        "topic": "Jump Point Physics",
        "briefing": "Bridge Lore Briefing: Nick Croshaw discovered the first Jump Point in 2271 after noticing quantum anomalies near Sol. Modern Jump Drives stabilize the wormhole mouth, yet touching the tunnel walls in Pyro-Stanton transit still shears hull plating instantly.",
    },
    {
        "topic": "Nyx & Levski Freeholders",
        "briefing": "Bridge Lore Briefing: Levski inside the Delamar planetoid was founded by anti-Messer political activists seeking a stateless commune. Surrounded by the dense Glaciem Asteroid Ring, Nyx remains a haven for independent deep-space miners and smugglers.",
    },
)


class QuantumBridgeRadio:
    """Delivers interactive Star Citizen trivia & lore briefings during long Quantum transits."""

    def __init__(self) -> None:
        self.pending_trivia: dict[str, str] | None = None
        self._trivia_idx: int = 0
        self._lore_idx: int = 0

    def next_segment(self, mode: str = "trivia", guess: str = "") -> dict[str, Any]:
        m = (mode or "trivia").strip().lower()
        if m == "answer" or (guess.strip() and self.pending_trivia):
            if not self.pending_trivia:
                return {
                    "mode": "info",
                    "spoken": "No active Quantum trivia question on the board — ask me to fire up a trivia round!",
                }
            card = self.pending_trivia
            self.pending_trivia = None
            g_low = guess.lower()
            hit = any(k.strip() in g_low for k in card["keywords"].split(",") if k.strip())
            verdict = "Spot on!" if hit else "Not quite!"
            return {
                "mode": "graded",
                "correct": hit,
                "spoken": f"{verdict} The answer is: {card['answer']}",
            }

        if m == "lore":
            seg = _SC_LORE_BRIEFINGS[self._lore_idx % len(_SC_LORE_BRIEFINGS)]
            self._lore_idx += 1
            return {
                "mode": "lore",
                "topic": seg["topic"],
                "spoken": seg["briefing"],
            }

        card = _SC_TRIVIA_DECK[self._trivia_idx % len(_SC_TRIVIA_DECK)]
        self._trivia_idx += 1
        self.pending_trivia = card
        return {
            "mode": "trivia",
            "question": card["question"],
            "spoken": card["question"],
        }
