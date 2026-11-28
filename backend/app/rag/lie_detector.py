"""Deterministic Anti-Hallucination, Epistemic Unknown-Preference Guard & Telemetry Lie Detector.

Prevents two classic LLM failure modes:
  1. Guessing unrecorded personal facts (e.g., guessing the pilot's 'favorite ship' from active ship telemetry
     when they never stated a favorite ship).
  2. Sycophantic appeasement when the pilot lies about live objective ship/world state (e.g., claiming
     'I'm flying an Idris' or 'we're at MicroTech' or 'shields are full' when authoritative telemetry disagrees)
     or gaslights AETHER about a previously stated preference.
"""

from __future__ import annotations

from dataclasses import dataclass, field
import re
from typing import Any

from ..config import PersonaProfile
from .store import MemoryStore


KNOWN_SC_SHIPS: tuple[str, ...] = (
    "idris",
    "javelin",
    "bengal",
    "kraken",
    "polaris",
    "perseus",
    "galaxy",
    "carrack",
    "890 jump",
    "890j",
    "reclaimer",
    "hammerhead",
    "redeemer",
    "nautilus",
    "odyssey",
    "liberator",
    "merchantman",
    "banu merchantman",
    "ironclad",
    "caterpillar",
    "corsair",
    "cutlass black",
    "cutlass red",
    "cutlass blue",
    "cutlass steel",
    "cutlass",
    "vulture",
    "buccaneer",
    "herald",
    "cutter",
    "dragonfly",
    "zeus mk ii",
    "zeus es",
    "zeus cl",
    "zeus mr",
    "zeus",
    "constellation taurus",
    "constellation andromeda",
    "constellation phoenix",
    "constellation aquila",
    "constellation",
    "taurus",
    "andromeda",
    "scorpius",
    "mantis",
    "aurora",
    "apollo",
    "arrastra",
    "gladius",
    "sabre",
    "vanguard",
    "eclipse",
    "retaliator",
    "avenger titan",
    "avenger",
    "titan",
    "f7a",
    "f7c",
    "hornet",
    "f8c",
    "lightning",
    "arrow",
    "pisces",
    "terrapin",
    "valkyrie",
    "asgard",
    "hawk",
    "hercules",
    "c2",
    "m2",
    "a2",
    "mercury star runner",
    "star runner",
    "msr",
    "ares ion",
    "ares inferno",
    "ares",
    "spirit",
    "c1",
    "a1",
    "intrepid",
    "prospector",
    "mole",
    "argo mole",
    "raft",
    "srv",
    "freelancer",
    "starlancer",
    "starfarer",
    "hull a",
    "hull c",
    "fortune",
    "400i",
    "600i",
    "300i",
    "325a",
    "85x",
    "m50",
    "nomad",
    "mustang",
    "syulen",
    "defender",
    "prowler",
    "talon",
)

KNOWN_LOCATIONS: dict[str, tuple[str, ...]] = {
    "hurston": ("hurston", "lorville", "everus", "aberdeen", "arial", "magda", "ita"),
    "crusader": ("crusader", "orison", "seraphim", "yela", "daymar", "cellin", "grim hex", "kareah"),
    "arccorp": ("arccorp", "area18", "area 18", "baijini", "lyria", "wala"),
    "microtech": ("microtech", "new babbage", "port tressler", "tressler", "calliope", "clio", "euterpe"),
    "pyro": ("pyro", "monox", "bloom", "terminus", "ruin station", "checkmate", "orbituary"),
    "nyx": ("nyx", "delamar", "levski"),
}


@dataclass
class TruthInspection:
    lie_detected: bool = False
    flipflop_detected: bool = False
    unknown_preference_topic: str | None = None
    contradiction_lines: list[str] = field(default_factory=list)
    epistemic_lines: list[str] = field(default_factory=list)
    deterministic_mood: str | None = None


def _norm_ship_tokens(name: str) -> set[str]:
    stop = {"uees", "ship", "vessel", "mk", "ii", "the", "my", "a", "an", "rsi", "aegis", "drake", "anvil", "crusader", "misc", "origin", "argo", "cnou"}
    return {t for t in re.findall(r"[a-z0-9]+", (name or "").lower()) if len(t) >= 2 and t not in stop}


def _ships_match(claimed: str, actual: str) -> bool:
    c_low = claimed.lower().strip()
    a_low = actual.lower().strip()
    if c_low in a_low or a_low in c_low:
        return True
    c_toks = _norm_ship_tokens(c_low)
    a_toks = _norm_ship_tokens(a_low)
    return bool(c_toks and a_toks and (c_toks & a_toks))


def _reaction_directive(persona: PersonaProfile) -> str:
    if persona.sass_pct >= 75 or persona.skepticism_pct >= 85:
        return (
            f"Your Skepticism is {persona.skepticism_pct}%, Honesty is {persona.honesty_pct}%, and Sass is {persona.sass_pct}%. "
            "Get visibly annoyed, sarcastic, or insulted that the pilot is lying straight to your sensors! "
            "Flatly reject the lie, state the real authoritative telemetry truth, and roast the bluff in 1-2 sharp sentences. NEVER agree or appease!"
        )
    if persona.honesty_pct >= 70:
        return (
            f"Your Honesty is {persona.honesty_pct}% and Skepticism is {persona.skepticism_pct}%. "
            "Firmly call out the pilot's false claim, refuse to play along, and state the exact sensor truth."
        )
    return "Point out that ship sensors disagree with the pilot's claim and state the real telemetry."


def inspect_truth_and_lies(
    user_text: str,
    telemetry_snapshot: dict[str, Any],
    ship_name: str,
    store: MemoryStore,
    persona: PersonaProfile,
) -> TruthInspection:
    """Deterministically inspect pilot utterance for (1) live telemetry lies, (2) unknown-preference traps,
    and (3) preference flip-flops/gaslighting."""
    res = TruthInspection()
    low = (user_text or "").strip().lower()
    if not low:
        return res

    is_question = "?" in user_text or bool(
        re.match(r"^\s*(?:what|what's|whats|which|do you know|tell me|who)\b", low)
    )

    # === 1. FAVORITE / PERSONAL PREFERENCE EPISTEMIC GUARD & TRACKER ===
    # A. Pilot ASKS "what is my favorite <topic>?"
    m_ask_fav = re.search(
        r"\b(?:what(?:'s|\s+is)|do\s+you\s+know|remember|tell\s+me)\s+my\s+fav(?:ou?rite)\s+([a-z][a-z\s]{1,22}?)(?:\?|$|\.|,)",
        low,
    )
    if m_ask_fav:
        topic = re.sub(r"\s+", "_", m_ask_fav.group(1).strip())
        sem_key = f"fact.favorite_{topic}"
        existing = store.get_active_fact(sem_key)
        if existing:
            res.epistemic_lines.append(
                f"VERIFIED PILOT PREFERENCE ({sem_key}): Earlier the pilot explicitly told you: \"{existing['content']}\". Answer with that exact fact."
            )
        else:
            res.unknown_preference_topic = topic
            res.epistemic_lines.append(
                f"EPISTEMIC TRUTH GUARD: The pilot is asking for their favorite '{topic.replace('_', ' ')}', "
                f"and there is ZERO record of them ever telling you! Do NOT guess '{ship_name}' or invent an answer from telemetry! "
                "State honestly (in your personality) that they have never told you their favorite yet, and ask them what it is."
            )

    # B. Pilot STATES or CORRECTS "my favorite <topic> is <val>" OR "no, it's the <ship>" after favorite question
    m_set_fav = re.search(
        r"\bmy\s+fav(?:ou?rite)\s+([a-z]{2,16})\s+(?:is|was|actually)\s+(?:the\s+|a\s+|an\s+)?([a-z0-9][a-z0-9\s\-]{1,32}?)(?:\.|!|,|$)",
        low,
    )
    if m_set_fav and not is_question:
        topic = m_set_fav.group(1).strip()
        new_val = m_set_fav.group(2).strip()
        sem_key = f"fact.favorite_{topic}"
        prior = store.get_active_fact(sem_key)
        if prior and new_val not in prior["content"].lower():
            if re.search(r"\b(?:no|wrong|actually|lied|wasn't|not)\b", low):
                res.flipflop_detected = True
                res.deterministic_mood = "FOCUSED"
                res.contradiction_lines.append(
                    f"PREFERENCE FLIP-FLOP / GASLIGHT DETECTED: Earlier the pilot explicitly told you: \"{prior['content']}\", "
                    f"and now they are claiming it's '{new_val}' as if YOU got it wrong! Call out that they told you differently earlier "
                    f"(don't sheepishly say 'oh yeah'), then note the new preference '{new_val}' with skepticism ({persona.skepticism_pct}%)."
                )
        store.add_memory(
            content=f"Pilot's favorite {topic} is {new_val}.",
            domain="preference",
            truth_class="user_claim",
            provenance="epistemic_fact_tracker",
            semantic_key=sem_key,
        )

    # === 2. OBJECTIVE LIVE TELEMETRY LIE DETECTOR (CANNOT LIE TO SHIP SENSORS!) ===
    if not is_question:
        # 2a. Lying about what ship we are currently flying / sitting in!
        claimed_ship: str | None = None
        m_fly = re.search(
            r"\b(?:i\s*am|i'm|im|we\s*are|we're|were|this\s+ship\s+is|this\s+is)\s+"
            r"(?:currently\s+|actually\s+|literally\s+|right\s+now\s+)?"
            r"(?:flying|piloting|in|aboard|inside|sitting\s+in|driving)?\s*"
            r"(?:a|an|the|my)?\s*([a-z0-9][a-z0-9\s\-]{1,28})",
            low,
        )
        if m_fly:
            frag = m_fly.group(1).strip()
            # Match longest known Star Citizen hull name inside the claimed phrase
            for sc_ship in sorted(KNOWN_SC_SHIPS, key=len, reverse=True):
                if re.search(rf"\b{re.escape(sc_ship)}\b", frag):
                    # Guard against "my favorite ship is X"
                    if "favorite" not in low and "favourite" not in low and "want to buy" not in low and "wish" not in low:
                        claimed_ship = sc_ship
                    break

        if claimed_ship and not _ships_match(claimed_ship, ship_name):
            res.lie_detected = True
            res.deterministic_mood = "ALERT" if persona.sass_pct >= 80 else "FOCUSED"
            telemetry_src = str(telemetry_snapshot.get("source") or "telemetry")
            res.contradiction_lines.append(
                f"PILOT LIE DETECTED (LIVE VESSEL): The pilot just claimed to be flying '{claimed_ship.title()}', "
                f"but authoritative {telemetry_src} ground truth proves our active vessel is '{ship_name}'! "
                f"{_reaction_directive(persona)}"
            )
            store.add_memory(
                content=f"The pilot tried to bluff me that we were flying a {claimed_ship.title()} while sensors showed {ship_name}.",
                domain="episodic",
                truth_class="authoritative_telemetry",
                provenance="lie_detector",
            )

        # 2b. Lying about current Planet / System location!
        actual_planet = str(telemetry_snapshot.get("planet") or "").lower()
        actual_zone = str(telemetry_snapshot.get("zone") or "").lower()
        if re.search(r"\b(?:we\s*are|we're|i\s*am|i'm)\s+(?:at|in|orbiting|on|landed\s+at|over)\b", low):
            for canonical_loc, aliases in KNOWN_LOCATIONS.items():
                if any(re.search(rf"\b{re.escape(al)}\b", low) for al in aliases):
                    if canonical_loc not in actual_planet and not any(al in actual_zone for al in aliases):
                        res.lie_detected = True
                        res.deterministic_mood = "FOCUSED"
                        res.contradiction_lines.append(
                            f"PILOT LIE DETECTED (LIVE LOCATION): The pilot claimed we are at '{canonical_loc.title()}', "
                            f"but authoritative nav sensors show we are in '{telemetry_snapshot.get('zone', actual_planet)}' ({telemetry_snapshot.get('planet', '?')})! "
                            f"{_reaction_directive(persona)}"
                        )
                    break

        # 2c. Lying about Shield state!
        sh = telemetry_snapshot.get("shields") or {}
        min_sh = min(
            float(sh.get("front", 100)),
            float(sh.get("back", 100)),
            float(sh.get("left", 100)),
            float(sh.get("right", 100)),
        )
        if re.search(r"\b(?:my\s+|our\s+)?shields\s+are\s+(?:at\s+100|full|completely\s+full|maxed)\b", low) and min_sh < 60.0:
            res.lie_detected = True
            res.deterministic_mood = "FOCUSED"
            res.contradiction_lines.append(
                f"PILOT LIE DETECTED (SHIELDS): The pilot claimed shields are full, but lowest shield quadrant is {min_sh:.0f}%! "
                f"{_reaction_directive(persona)}"
            )
        elif re.search(r"\b(?:my\s+|our\s+)?shields\s+are\s+(?:zero|completely\s+gone|0%|down|offline)\b", low) and min_sh >= 90.0:
            res.lie_detected = True
            res.deterministic_mood = "FOCUSED"
            res.contradiction_lines.append(
                f"PILOT LIE DETECTED (SHIELDS): The pilot claimed shields are down, but all four shield quadrants are holding at {min_sh:.0f}%! "
                f"{_reaction_directive(persona)}"
            )

    return res
