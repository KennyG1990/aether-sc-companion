"""Read-Only Real-Time Star Citizen `Game.log` Tailer & Black-Box Forensics (100% Easy Anti-Cheat Safe).

Reads standard retail `StarCitizen\\LIVE\\Game.log` incrementally without touching `StarCitizen.exe` memory.
Verified against live Star Citizen 4.10.0 (`pub-sc-alpha-4100-13165946`) log patterns:
  - Live PU Shard: `<Join PU> ... shard[pub_use1b_13165946_160]` (distinct from menu `ShardId[local_shard]`)
  - 30k / Replication Stall Guard: `<Channel Disconnected> cause=30000...` (excluding `SC_Frontend`), `<Server Error>`
  - Ship Boarding & Crew Roster: `WingmanBeta has joined the channel 'RSI Perseus : PilotAlpha'`
  - `"Star Citizen'd"` Bug Autopsy: Distinguishes `TransitCarriage` elevator / ramp physics kills from PvP/NPC kills
  - Quantum Navigation: `[QuantumTravel]` / `<QuantumTravel>` state transitions
  - Live ATC Comms & Mission Completion
"""

from __future__ import annotations

from pathlib import Path
import re
import time
from typing import Any, Callable

from .grpc_bridge import discover_star_citizen_exe


_LOC_MAP: list[tuple[str, str, str]] = [
    ("pyro_gateway", "Pyro Gateway", "Stanton-Pyro Jump Point Gateway"),
    ("stanton_gateway", "Stanton Gateway", "Pyro-Stanton Jump Point Gateway"),
    ("nyx_gateway", "Nyx Gateway", "Jump Point Gateway (Nyx)"),
    ("stanton1_lorville", "Hurston", "Lorville (Hurston)"),
    ("everus", "Hurston", "Everus Harbor (Hurston Orbit)"),
    ("aberdeen", "Hurston", "Aberdeen (Hurston Moon)"),
    ("arial", "Hurston", "Arial (Hurston Moon)"),
    ("magda", "Hurston", "Magda (Hurston Moon)"),
    ("ita", "Hurston", "Ita (Hurston Moon)"),
    ("stanton_1", "Hurston", "Hurston Orbit"),
    ("stanton1", "Hurston", "Hurston Orbit"),
    ("stanton2_orison", "Crusader", "Orison (Crusader)"),
    ("orison", "Crusader", "Orison (Crusader)"),
    ("seraphim", "Crusader", "Seraphim Station (Crusader Orbit)"),
    ("grimhex", "Crusader", "Grim HEX (Yela Belt)"),
    ("grim_hex", "Crusader", "Grim HEX (Yela Belt)"),
    ("yela", "Crusader", "Yela Orbit"),
    ("daymar", "Crusader", "Daymar Surface"),
    ("cellin", "Crusader", "Cellin Orbit"),
    ("stanton_2_crusader", "Crusader", "Crusader Orbit"),
    ("stanton2", "Crusader", "Crusader Orbit"),
    ("stanton3_area18", "ArcCorp", "Area18 (ArcCorp)"),
    ("area18", "ArcCorp", "Area18 (ArcCorp)"),
    ("baijini", "ArcCorp", "Baijini Point (ArcCorp Orbit)"),
    ("lyria", "ArcCorp", "Lyria (ArcCorp Moon)"),
    ("wala", "ArcCorp", "Wala (ArcCorp Moon)"),
    ("stanton_3", "ArcCorp", "ArcCorp Orbit"),
    ("stanton3", "ArcCorp", "ArcCorp Orbit"),
    ("stanton4_newbabbage", "MicroTech", "New Babbage (MicroTech)"),
    ("newbabbage", "MicroTech", "New Babbage (MicroTech)"),
    ("tressler", "MicroTech", "Port Tressler (MicroTech Orbit)"),
    ("calliope", "MicroTech", "Calliope (MicroTech Moon)"),
    ("clio", "MicroTech", "Clio (MicroTech Moon)"),
    ("euterpe", "MicroTech", "Euterpe (MicroTech Moon)"),
    ("stanton_4", "MicroTech", "MicroTech Orbit"),
    ("stanton4", "MicroTech", "MicroTech Orbit"),
    # Pyro System (Star Citizen 4.x)
    ("ruinstation", "Terminus", "Ruin Station (Terminus)"),
    ("ruin_station", "Terminus", "Ruin Station (Terminus)"),
    ("checkmate", "Monox", "Checkmate Station (Monox)"),
    ("orbituary", "Bloom", "Orbituary Station (Bloom)"),
    ("patchcity", "Pyro V", "Patch City (Pyro V)"),
    ("ignis", "Pyro V", "Ignis (Pyro V Moon)"),
    ("vatra", "Pyro V", "Vatra (Pyro V Moon)"),
    ("adir", "Pyro V", "Adir (Pyro V Moon)"),
    ("fairo", "Pyro V", "Fairo (Pyro V Moon)"),
    ("fuego", "Pyro V", "Fuego (Pyro V Moon)"),
    ("vuur", "Pyro V", "Vuur (Pyro V Moon)"),
    ("pyro5", "Pyro V", "Pyro V Orbit"),
    ("pyro_5", "Pyro V", "Pyro V Orbit"),
    ("pyro4", "Pyro IV", "Pyro IV Orbit"),
    ("pyro_4", "Pyro IV", "Pyro IV Orbit"),
    ("bloom", "Bloom", "Bloom (Pyro III)"),
    ("pyro3", "Bloom", "Bloom (Pyro III)"),
    ("pyro_3", "Bloom", "Bloom (Pyro III)"),
    ("monox", "Monox", "Monox (Pyro II)"),
    ("pyro2", "Monox", "Monox (Pyro II)"),
    ("pyro_2", "Monox", "Monox (Pyro II)"),
    ("pyro1", "Pyro I", "Pyro I Orbit"),
    ("pyro_1", "Pyro I", "Pyro I Orbit"),
    ("terminus", "Terminus", "Terminus (Pyro VI)"),
    ("pyro6", "Terminus", "Terminus (Pyro VI)"),
    ("pyro_6", "Terminus", "Terminus (Pyro VI)"),
    ("pyro", "Bloom", "Pyro System"),
    # Nyx System
    ("levski", "Delamar", "Levski (Delamar, Nyx)"),
    ("delamar", "Delamar", "Delamar Orbit (Nyx)"),
    ("glaciem", "Glaciem Ring", "Glaciem Asteroid Ring (Nyx)"),
]

_PLAYER_RE = re.compile(r"Player\[([A-Za-z0-9_\-]{3,32})\]")
_PU_SHARD_RE = re.compile(r"\bshard(?:Id)?\[([A-Za-z0-9_\-]{5,64})\]", re.IGNORECASE)
_ENV_BUILD_RE = re.compile(r"Env:\s*(pub-sc-[A-Za-z0-9_\-]+)", re.IGNORECASE)
_LOC_RE = re.compile(r"(?:Location\[([A-Za-z0-9_\-]+)\]|zone\s+\[(OOC_[A-Za-z0-9_\-]+))", re.IGNORECASE)
_CHANNEL_MEMBER_RE = re.compile(
    r"\b([A-Za-z0-9_\-]{3,32})\s+has\s+(joined|left)\s+the\s+channel\s+'([A-Za-z0-9][A-Za-z0-9 _\-]{2,42})\s*:\s*([A-Za-z0-9_\-]{3,32})'"
)
_SHIP_CHANNEL_RE = re.compile(r"channel\s+'([A-Za-z0-9][A-Za-z0-9 _\-]{2,42})\s*:\s*([A-Za-z0-9_\-]{3,32})'")
_ATC_RE = re.compile(
    r"CSCCommsComponent::DoEstablishCommunicationCommon:.*for\s+([A-Za-z0-9_\-]+)\s+\[\d+\].*AImodule_ATC_([A-Za-z0-9_]+)",
    re.IGNORECASE,
)
_MISSION_COMPLETE_RE = re.compile(
    r"<EndMission>.*Player\[([A-Za-z0-9_\-]+)\].*CompletionType\[Complete\]", re.IGNORECASE
)
_ACTOR_DEATH_RE = re.compile(
    r"(?:<Actor Death>|CActor::Kill)\s*'([^']+)'\s*\[\d+\]\s*in zone\s*'([^']+)'.*?killed by\s*'([^']+)'"
    r"(?:.*?using\s*'([^']+)')?(?:.*?damage type\s*'([^']+)')?",
    re.IGNORECASE,
)
_VEHICLE_DESTROY_RE = re.compile(
    r"<Vehicle Destruction>.*Vehicle\s*'([^']+)'\s*\[\d+\]\s*in zone\s*'([^']+)'.*caused by\s*'([^']+)'",
    re.IGNORECASE,
)
_QUANTUM_STATE_RE = re.compile(
    r"(?:<QuantumTravel>|\[QuantumTravel\])(.*)$",
    re.IGNORECASE,
)
_CHANNEL_DISCONNECT_RE = re.compile(
    r"<Channel Disconnected>\s+cause=(\d+)\s+reason=\"([^\"]*)\"",
    re.IGNORECASE,
)
_SERVER_STALL_RE = re.compile(
    r"(?:<Server Error>|<ServerRecovery\s+Start>|ReplicationLayer.*?(?:Stall|Lost|Timeout)|<ContextEstablisherTaskFinished>.*?status=\"Failed\")",
    re.IGNORECASE,
)
_SERVER_RECOVERED_RE = re.compile(
    r"(?:<ServerRecovery\s+(?:End|Complete)>|ReplicationLayer.*?Recovered|<Change Server End>.*?IsOnline\[1\])",
    re.IGNORECASE,
)


def format_shard_label(shard_id: str) -> str:
    """Convert raw PU shard ID like `pub_use1b_13165946_160` into `US-East · Shard 160`."""
    raw = (shard_id or "").strip()
    if not raw or raw.lower() == "local_shard":
        return "Offline / Menu"
    low = raw.lower()
    region = "PU"
    if "use" in low:
        region = "US-East"
    elif "usw" in low:
        region = "US-West"
    elif "usc" in low:
        region = "US-Central"
    elif "euw" in low or "euc" in low:
        region = "EU"
    elif "apse2" in low or "aus" in low:
        region = "AUS"
    elif "ap" in low:
        region = "Asia"
    m_num = re.search(r"_(\d{1,4})$", raw)
    if m_num:
        return f"{region} · Shard {m_num.group(1)}"
    return f"{region} ({raw[:22]})"


def classify_death_autopsy(
    victim: str,
    killer_raw: str,
    weapon_raw: str = "",
    dmg_type: str = "",
    own_ship: str = "",
) -> dict[str, Any]:
    """Distinguish genuine PvP/NPC combat kills from classic `'Star Citizen'd'` physics/elevator jank."""
    kl = (killer_raw or "").lower()
    wl = (weapon_raw or "").lower()
    dl = (dmg_type or "").lower()
    own_slug = re.sub(r"[^a-z0-9]+", "_", (own_ship or "").lower()).strip("_")

    if any(tok in kl or tok in wl for tok in ("transitcarriage", "elevator", "tram", "shuttle", "metro")):
        return {
            "autopsy_kind": "STAR_CITIZENED_ELEVATOR",
            "is_bug_death": True,
            "is_player_killer": False,
            "quips": "Assassinated by Star Citizen's undefeated apex predator: a broken transit elevator.",
        }

    is_self = bool(victim and victim.lower() == kl)
    is_own_ship = bool(own_slug and own_slug in kl)
    is_env_jank = any(
        tok in kl or tok in wl or tok in dl
        for tok in ("hangardoor", "ramp", "airlock", "unknown", "crush", "fall", "suffocat", "killbox")
    )
    if is_self or is_own_ship or is_env_jank:
        return {
            "autopsy_kind": "STAR_CITIZENED_PHYSICS",
            "is_bug_death": True,
            "is_player_killer": False,
            "quips": "Classic Star Citizen physics-grid betrayal — killed by geometry, hangar doors, or your own ramp.",
        }

    # Check if killer looks like a human RSI handle vs a spawned AI entity (`Pirate_Gladius_928964794925`)
    has_entity_id = bool(re.search(r"_\d{5,}$", killer_raw or ""))
    npc_markers = ("pirate", "ninetails", "xenothreat", "vanduul", "kopion", "marok", "turret", "security", "ai_")
    is_player = bool(
        not has_entity_id
        and re.match(r"^[A-Za-z0-9_\-]{3,32}$", killer_raw or "")
        and not any(m in kl for m in npc_markers)
    )
    return {
        "autopsy_kind": "PVP_KILL" if is_player else "NPC_COMBAT_KILL",
        "is_bug_death": False,
        "is_player_killer": is_player,
        "quips": f"Downed in combat by {'player ' if is_player else ''}{_clean_entity_name(killer_raw)}.",
    }


def resolve_gamelog_path(configured_exe_path: str = "") -> Path | None:
    """Locate `Game.log` in the Star Citizen install root (e.g. `G:\\StarCitizen\\LIVE\\Game.log`)."""
    found, exe_str = discover_star_citizen_exe(configured_exe_path)
    candidates: list[Path] = []
    if found and exe_str:
        exe_p = Path(exe_str)
        candidates.append(exe_p.parent.parent / "Game.log")
        candidates.append(exe_p.parent / "Game.log")
    for drive in ("G:", "C:", "D:", "E:", "F:"):
        candidates.append(Path(f"{drive}\\StarCitizen\\LIVE\\Game.log"))
        candidates.append(Path(f"{drive}\\Roberts Space Industries\\StarCitizen\\LIVE\\Game.log"))
        candidates.append(Path(f"{drive}\\Program Files\\Roberts Space Industries\\StarCitizen\\LIVE\\Game.log"))
    for c in candidates:
        try:
            if c.is_file():
                return c
        except OSError:
            continue
    return None


def _decode_location(raw_loc: str) -> tuple[str, str] | None:
    low = raw_loc.lower()
    for token, planet, pretty_zone in _LOC_MAP:
        if token in low:
            return planet, pretty_zone
    return None


def _clean_entity_name(raw_name: str) -> str:
    """Strip trailing numeric entity IDs like `Pirate_Gladius_928964794925` -> `Pirate Gladius`."""
    cleaned = re.sub(r"_\d{5,}$", "", (raw_name or "").strip())
    return cleaned.replace("_", " ").strip() or raw_name


class StarCitizenGameLogWatcher:
    """Incremental read-only tailer, 30k survival guard, crew tracker & black-box forensic analyzer."""

    def __init__(
        self,
        configured_exe_path: str = "",
        kos_lookup: Callable[[str], dict[str, Any] | None] | None = None,
    ) -> None:
        self.configured_exe_path = configured_exe_path
        self._kos_lookup = kos_lookup
        self.log_path: Path | None = resolve_gamelog_path(configured_exe_path)
        self._offset: int = 0
        self.pilot_handle: str = ""
        self.detected_shard: str = ""
        self.detected_build: str = ""
        self.detected_ship: str = ""
        self.detected_planet: str = ""
        self.detected_zone: str = ""
        self.in_quantum: bool = False
        self.aboard_crew: list[str] = []
        self.server_stall_active: bool = False
        self.server_stall_started_at: float = 0.0
        self.server_stall_reason: str = ""
        self.last_death: dict[str, Any] | None = None
        self.events_parsed: int = 0
        self.last_event_at: float | None = None
        self._last_atc_at: float = 0.0
        self._last_qt_event_at: float = 0.0
        self._channel_debounce: dict[tuple[str, str], float] = {}
        self._bootstrapped: bool = False

    def set_kos_lookup(self, fn: Callable[[str], dict[str, Any] | None]) -> None:
        self._kos_lookup = fn

    def bootstrap_from_tail(self, max_bytes: int = 786_432) -> dict[str, Any]:
        """Read `Game.log` header (for shard/build) + tail (for live ship, crew, location, and recent death)."""
        self.log_path = resolve_gamelog_path(self.configured_exe_path)
        if not self.log_path or not self.log_path.is_file():
            return self.status_dict()
        try:
            size = self.log_path.stat().st_size
            with self.log_path.open("r", encoding="utf-8", errors="replace") as fh:
                head_limit = min(size, 1_572_864)
                while fh.tell() < head_limit:
                    line = fh.readline()
                    if not line:
                        break
                    self._parse_line(line, emit_events=False)

                read_from = max(fh.tell(), size - max_bytes)
                if not self.detected_shard and fh.tell() < read_from:
                    while fh.tell() < read_from:
                        line = fh.readline()
                        if not line:
                            break
                        if "shard[" in line or "shardId[" in line or "has joined the channel" in line or "has left the channel" in line:
                            self._parse_line(line, emit_events=False)

                if read_from < size:
                    fh.seek(read_from)
                    if read_from > 0:
                        fh.readline()
                    for line in fh:
                        self._parse_line(line, emit_events=False)
                else:
                    fh.seek(size)
                self._offset = fh.tell()
            # Never leave a historical bootstrap stall active at boot
            self.server_stall_active = False
            self._bootstrapped = True
        except OSError:
            pass
        return self.status_dict()

    def poll_new_events(self) -> list[dict[str, Any]]:
        """Read only newly appended lines from `Game.log` and return structured live game events."""
        if not self.log_path or not self.log_path.is_file():
            self.log_path = resolve_gamelog_path(self.configured_exe_path)
            if not self.log_path:
                return []
        if not self._bootstrapped:
            self.bootstrap_from_tail()
            return []

        events: list[dict[str, Any]] = []
        try:
            size = self.log_path.stat().st_size
            if size < self._offset:
                self._offset = 0
            if size == self._offset:
                return []
            with self.log_path.open("r", encoding="utf-8", errors="replace") as fh:
                fh.seek(self._offset)
                for line in fh:
                    ev = self._parse_line(line, emit_events=True)
                    if ev:
                        events.append(ev)
                self._offset = fh.tell()
        except OSError:
            return []
        return events

    def parse_raw_lines_for_test(self, lines: list[str], emit_events: bool = True) -> list[dict[str, Any]]:
        """Deterministic helper for unit tests to feed synthetic/captured Game.log lines."""
        out: list[dict[str, Any]] = []
        for ln in lines:
            ev = self._parse_line(ln, emit_events=emit_events)
            if ev:
                out.append(ev)
        return out

    def _clear_server_stall_if_active(self, now: float, emit_events: bool) -> dict[str, Any] | None:
        if not self.server_stall_active:
            return None
        elapsed = max(1, int(round(now - self.server_stall_started_at)))
        self.server_stall_active = False
        self.server_stall_reason = ""
        if emit_events:
            self.events_parsed += 1
            self.last_event_at = now
            return {
                "kind": "SERVER_RECOVERED",
                "elapsed_sec": elapsed,
                "summary": f"Shard replication recovered after {elapsed} seconds! Ship and cargo state preserved.",
            }
        return None

    def _parse_line(self, line: str, emit_events: bool = True) -> dict[str, Any] | None:
        now = time.time()

        mb = _ENV_BUILD_RE.search(line)
        if mb:
            self.detected_build = mb.group(1).strip()

        # 0a. 30k / Replication Layer Stall Guard (strictly ignores offline SC_Frontend / <local> menu teardown!)
        m_disc = _CHANNEL_DISCONNECT_RE.search(line)
        if m_disc:
            cause_code = m_disc.group(1)
            reason_txt = m_disc.group(2)
            is_frontend_menu = ('gamerules="SC_Frontend"' in line) or ("remoteAddr=<local>" in line)
            if not is_frontend_menu and not self.server_stall_active:
                self.server_stall_active = True
                self.server_stall_started_at = now
                self.server_stall_reason = f"Code {cause_code} ({reason_txt})"
                if emit_events:
                    self.events_parsed += 1
                    self.last_event_at = now
                    is_30k = cause_code.startswith("300")
                    tag_30k = f"Error {cause_code} (30k-class disconnect)" if is_30k else f"Disconnect {cause_code}"
                    return {
                        "kind": "SERVER_STALL_DETECTED",
                        "cause": cause_code,
                        "reason": reason_txt,
                        "summary": (
                            f"Heads up — {tag_30k}: {reason_txt}. DO NOT Alt+F4 right away; let the Replication Layer "
                            "attempt shard recovery or stow your vessel cleanly!"
                        ),
                    }

        if _SERVER_STALL_RE.search(line) and 'gamerules="SC_Frontend"' not in line:
            if not self.server_stall_active:
                self.server_stall_active = True
                self.server_stall_started_at = now
                self.server_stall_reason = "Replication Layer Stall"
                if emit_events:
                    self.events_parsed += 1
                    self.last_event_at = now
                    return {
                        "kind": "SERVER_STALL_DETECTED",
                        "cause": "REPLICATION_STALL",
                        "reason": "Server Error / Replication Stall",
                        "summary": (
                            "Server Error stall detected in Game.log! Hands off Alt+F4 — stay seated while the "
                            "Replication Layer recovers the shard so you don't lose your ship or cargo!"
                        ),
                    }

        if _SERVER_RECOVERED_RE.search(line) and self.server_stall_active:
            rec = self._clear_server_stall_if_active(now, emit_events)
            if rec:
                return rec

        # 0b. Live Persistent Universe Shard ID (ignores offline menu `local_shard`)
        msh = _PU_SHARD_RE.search(line)
        if msh:
            cand_shard = msh.group(1).strip()
            if cand_shard.lower() not in {"local_shard", "default", "none"}:
                prev_shard = self.detected_shard
                self.detected_shard = cand_shard
                self.server_stall_active = False
                if emit_events and cand_shard != prev_shard:
                    self.events_parsed += 1
                    self.last_event_at = now
                    pretty_sh = format_shard_label(cand_shard)
                    return {
                        "kind": "SHARD_JOINED",
                        "shard_id": cand_shard,
                        "shard_label": pretty_sh,
                        "summary": f"Connected to Persistent Universe {pretty_sh}.",
                    }

        if not self.pilot_handle:
            mp = _PLAYER_RE.search(line)
            if mp:
                self.pilot_handle = mp.group(1)

        # 1a. Live Ship Boarding / Crew Comms Channel (`WingmanBeta has joined the channel 'RSI Perseus : PilotAlpha'`)
        mc = _CHANNEL_MEMBER_RE.search(line)
        if mc:
            member_handle = mc.group(1).strip()
            join_or_leave = mc.group(2).lower()
            ship_clean = mc.group(3).strip()
            owner_handle = mc.group(4).strip()

            if not self.pilot_handle or owner_handle.lower() == self.pilot_handle.lower():
                self.pilot_handle = owner_handle
                prev_ship = self.detected_ship
                was_aboard = any(c.lower() == member_handle.lower() for c in self.aboard_crew)
                self.detected_ship = ship_clean

                if member_handle.lower() != owner_handle.lower():
                    if join_or_leave == "joined":
                        if not was_aboard:
                            self.aboard_crew.append(member_handle)
                    else:
                        self.aboard_crew = [c for c in self.aboard_crew if c.lower() != member_handle.lower()]

                    # If we just learned our own ship from an untracked 'left channel' line, emit SHIP_DETECTED!
                    if emit_events and ship_clean != prev_ship and join_or_leave == "left" and not was_aboard:
                        self.events_parsed += 1
                        self.last_event_at = now
                        return {
                            "kind": "SHIP_DETECTED",
                            "ship_name": ship_clean,
                            "pilot_handle": owner_handle,
                            "summary": f"Ship telemetry linked to your {ship_clean}.",
                        }

                    if emit_events:
                        deb_key = (member_handle.lower(), join_or_leave)
                        last_t = self._channel_debounce.get(deb_key, 0.0)
                        if now - last_t >= 25.0:
                            self._channel_debounce[deb_key] = now
                            self.events_parsed += 1
                            self.last_event_at = now

                            kos_hit = self._kos_lookup(member_handle) if self._kos_lookup else None
                            if join_or_leave == "joined" and kos_hit:
                                reason_str = kos_hit.get("reason") or "Marked hostile"
                                return {
                                    "kind": "KOS_STOWAWAY_ALERT",
                                    "handle": member_handle,
                                    "ship_name": ship_clean,
                                    "threat_level": kos_hit.get("threat_level", "KOS"),
                                    "summary": (
                                        f"RED ALERT — STOWAWAY DETECTED! KOS target {member_handle} ({reason_str}) "
                                        f"just boarded your {ship_clean} interior comms channel!"
                                    ),
                                }
                            if join_or_leave == "joined":
                                return {
                                    "kind": "CREW_BOARDED",
                                    "handle": member_handle,
                                    "ship_name": ship_clean,
                                    "aboard_crew": list(self.aboard_crew),
                                    "summary": f"{member_handle} stepped aboard your {ship_clean}.",
                                }
                            return {
                                "kind": "CREW_DEPARTED",
                                "handle": member_handle,
                                "ship_name": ship_clean,
                                "aboard_crew": list(self.aboard_crew),
                                "summary": f"{member_handle} disembarked from your {ship_clean}.",
                            }
                return None

        # 1b. Owned Ship Channel ('RSI Galaxy : PilotAlpha')
        ms = _SHIP_CHANNEL_RE.search(line)
        if ms:
            ship_clean = ms.group(1).strip()
            owner_handle = ms.group(2).strip()
            if not self.pilot_handle or owner_handle.lower() == self.pilot_handle.lower():
                self.pilot_handle = owner_handle
                prev_ship = self.detected_ship
                self.detected_ship = ship_clean
                if emit_events and ship_clean != prev_ship:
                    self.events_parsed += 1
                    self.last_event_at = now
                    return {
                        "kind": "SHIP_DETECTED",
                        "ship_name": ship_clean,
                        "pilot_handle": owner_handle,
                        "summary": f"Ship telemetry linked to your {ship_clean}.",
                    }

        # 2. Quantum Drive / Jump Tunnel Transitions
        mqt = _QUANTUM_STATE_RE.search(line)
        if mqt:
            qt_body = line.lower()
            own_ship_slug = re.sub(r"[^a-z0-9]+", "_", self.detected_ship.lower()).strip("_") if self.detected_ship else ""
            mentions_own_ship = bool(own_ship_slug and own_ship_slug in qt_body)
            is_enter = any(
                tok in qt_body
                for tok in ("entering quantum", "drive state: engaged", "state=engaged", "spooling", "jumping")
            ) or (mentions_own_ship and "finalstop=0" in qt_body)
            is_exit = any(
                tok in qt_body
                for tok in ("exited quantum", "arrived", "drive state: idle", "state=idle", "cooldown")
            ) or (mentions_own_ship and "finalstop=-1" in qt_body)

            if is_enter and not self.in_quantum:
                self.in_quantum = True
                if emit_events and (now - self._last_qt_event_at >= 20.0):
                    self._last_qt_event_at = now
                    self.events_parsed += 1
                    self.last_event_at = now
                    return {
                        "kind": "QUANTUM_ENGAGED",
                        "in_quantum": True,
                        "summary": "Quantum tunnel engaged — shield-drop alarms suppressed during transit.",
                    }
            elif is_exit and self.in_quantum:
                self.in_quantum = False
                if emit_events and (now - self._last_qt_event_at >= 10.0):
                    self._last_qt_event_at = now
                    self.events_parsed += 1
                    self.last_event_at = now
                    return {
                        "kind": "QUANTUM_ARRIVED",
                        "in_quantum": False,
                        "summary": "Dropped out of Quantum travel.",
                    }

        # 3. Location / Planet transitions
        ml = _LOC_RE.search(line)
        if ml:
            raw_loc = ml.group(1) or ml.group(2) or ""
            decoded = _decode_location(raw_loc)
            if decoded:
                planet, zone = decoded
                changed = zone != self.detected_zone
                self.detected_planet = planet
                self.detected_zone = zone
                self.in_quantum = False
                self.server_stall_active = False
                if emit_events and changed:
                    self.events_parsed += 1
                    self.last_event_at = now
                    return {
                        "kind": "LOCATION_CHANGED",
                        "planet": planet,
                        "zone": zone,
                        "summary": f"Nav update: arrived at {zone}.",
                    }

        # 4. Live ATC Comms Hail (debounced 30s)
        ma = _ATC_RE.search(line)
        if ma:
            handle = ma.group(1)
            atc_raw = re.sub(r"_\d+$", "", ma.group(2)).replace("ATC01", " ATC").replace("_", " ").strip()
            if not self.pilot_handle or handle.lower() == self.pilot_handle.lower():
                self.in_quantum = False
                self.server_stall_active = False
                if emit_events and (now - self._last_atc_at >= 30.0):
                    self._last_atc_at = now
                    self.events_parsed += 1
                    self.last_event_at = now
                    return {
                        "kind": "ATC_COMMS",
                        "station": atc_raw,
                        "summary": f"{atc_raw} channel active — hangar clearance acknowledged.",
                    }

        # 5. Mission Completed
        mm = _MISSION_COMPLETE_RE.search(line)
        if mm and emit_events:
            self.events_parsed += 1
            self.last_event_at = now
            return {
                "kind": "MISSION_COMPLETE",
                "summary": "Contract objective complete — aUEC payout registered.",
            }

        # 6. Black-Box Death, `"Star Citizen'd"` Bug Autopsy & Corpse Recovery Marker
        md = _ACTOR_DEATH_RE.search(line)
        if md:
            victim, zone_raw, killer = md.group(1), md.group(2), md.group(3)
            weapon = md.group(4) or ""
            dmg_type = md.group(5) or ""
            if self.pilot_handle and victim.lower() == self.pilot_handle.lower():
                decoded = _decode_location(zone_raw)
                planet = decoded[0] if decoded else (self.detected_planet or "Crusader")
                pretty_zone = decoded[1] if decoded else _clean_entity_name(zone_raw)
                killer_clean = _clean_entity_name(killer)
                weapon_clean = _clean_entity_name(weapon) if weapon else ""
                autopsy = classify_death_autopsy(
                    victim=victim,
                    killer_raw=killer,
                    weapon_raw=weapon,
                    dmg_type=dmg_type,
                    own_ship=self.detected_ship,
                )
                death_record = {
                    "planet": planet,
                    "zone": pretty_zone,
                    "raw_zone": zone_raw,
                    "killer": killer_clean,
                    "raw_killer": killer,
                    "weapon": weapon_clean,
                    "damage_type": dmg_type,
                    "autopsy_kind": autopsy["autopsy_kind"],
                    "is_bug_death": autopsy["is_bug_death"],
                    "is_player_killer": autopsy["is_player_killer"],
                    "timestamp": now,
                }
                self.last_death = death_record
                if emit_events:
                    self.events_parsed += 1
                    self.last_event_at = now
                    wpn_suffix = f" ({weapon_clean})" if weapon_clean else ""
                    if autopsy["is_bug_death"]:
                        summary_txt = f"{autopsy['quips']} Corpse marker pinned at {pretty_zone}."
                    else:
                        summary_txt = (
                            f"Vital signs flatlined at {pretty_zone} — downed by {killer_clean}{wpn_suffix}. "
                            "Corpse marker pinned."
                        )
                    return {
                        "kind": "PLAYER_DEATH",
                        **death_record,
                        "summary": summary_txt,
                    }
            elif emit_events and self._kos_lookup:
                # Check if a KOS target was spotted in the local kill feed!
                for handle_cand in (victim, killer):
                    kos_hit = self._kos_lookup(handle_cand)
                    if kos_hit:
                        decoded = _decode_location(zone_raw)
                        pretty_zone = decoded[1] if decoded else _clean_entity_name(zone_raw)
                        self.events_parsed += 1
                        self.last_event_at = now
                        return {
                            "kind": "KOS_CONTACT_ALERT",
                            "handle": handle_cand,
                            "zone": pretty_zone,
                            "threat_level": kos_hit.get("threat_level", "KOS"),
                            "summary": (
                                f"KOS Radar Hit: {handle_cand} ({kos_hit.get('reason', 'Marked KOS')}) "
                                f"is active right now in {pretty_zone}!"
                            ),
                        }

        # 7. Own-Ship Destruction Forensics
        mv = _VEHICLE_DESTROY_RE.search(line)
        if mv and emit_events:
            veh_raw, zone_raw, cause_raw = mv.group(1), mv.group(2), mv.group(3)
            own_slug = re.sub(r"[^a-z0-9]+", "_", self.detected_ship.lower()).strip("_") if self.detected_ship else ""
            if own_slug and own_slug in veh_raw.lower():
                decoded = _decode_location(zone_raw)
                pretty_zone = decoded[1] if decoded else _clean_entity_name(zone_raw)
                cause_clean = _clean_entity_name(cause_raw)
                self.events_parsed += 1
                self.last_event_at = now
                return {
                    "kind": "SHIP_DESTROYED",
                    "ship_name": self.detected_ship,
                    "zone": pretty_zone,
                    "killer": cause_clean,
                    "summary": f"Hull loss recorded on {self.detected_ship} at {pretty_zone} (caused by {cause_clean}).",
                }

        return None

    def status_dict(self) -> dict[str, Any]:
        stall_sec = (
            max(0, int(round(time.time() - self.server_stall_started_at)))
            if self.server_stall_active
            else 0
        )
        return {
            "available": bool(self.log_path and self.log_path.is_file()),
            "path": str(self.log_path) if self.log_path else "",
            "pilot_handle": self.pilot_handle,
            "detected_shard": self.detected_shard,
            "shard_label": format_shard_label(self.detected_shard),
            "detected_build": self.detected_build,
            "detected_ship": self.detected_ship,
            "detected_planet": self.detected_planet,
            "detected_zone": self.detected_zone,
            "in_quantum": self.in_quantum,
            "aboard_crew": list(self.aboard_crew),
            "server_stall": {
                "active": self.server_stall_active,
                "elapsed_sec": stall_sec,
                "reason": self.server_stall_reason,
            },
            "last_death": self.last_death,
            "events_parsed": self.events_parsed,
            "last_event_at": self.last_event_at,
        }
