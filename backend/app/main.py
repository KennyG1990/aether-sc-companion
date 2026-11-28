"""AETHER FastAPI Server (v0.3.0) — Strict Player2 60s Heartbeat, Own ElevenLabs, Persona Interview & Telemetry."""

from __future__ import annotations

import asyncio
import ctypes
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import time
from contextlib import asynccontextmanager
from typing import Any

from fastapi import FastAPI, File, HTTPException, Request, Response, UploadFile, WebSocket, WebSocketDisconnect
from fastapi.middleware.cors import CORSMiddleware
from fastapi.responses import FileResponse, HTMLResponse, JSONResponse, StreamingResponse
from fastapi.staticfiles import StaticFiles
import httpx
from pydantic import BaseModel

from .config import (
    AetherConfig,
    DATA_DIR,
    PersonaProfile,
    VALID_ORB_STYLES,
    is_frozen_exe,
    resolve_resource_path,
)
from .installer import (
    create_windows_lnk,
    get_desktop_shortcut_path,
    get_install_status,
    get_start_menu_shortcut_path,
    install_aether_to_directory,
    open_folder_in_explorer,
    pick_folder_windows,
    validate_install_dir,
)
from .integrations.spotify import SpotifyConnector
from .integrations.uex import UexTradeAdvisor
from .llm.catalog import ALL_KNOWN_TAGS
from .llm.router import LLMRouter
from .network.lobby import (
    EncryptedLobbyClient,
    EncryptedLobbyRelayHub,
    SquadStatePacket,
)
from .rag.compiler import PromptCompiler
from .rag.embeddings import embed_via_player2
from .rag.store import MemoryStore, parse_markdown_api_sections
from .security import (
    ALLOWED_LOCAL_ORIGINS,
    MAX_AUDIO_UPLOAD_BYTES,
    SlidingWindowRateLimiter,
    is_allowed_browser_origin,
    is_loopback_endpoint,
)
from .telemetry.actions import ActionExecutor
from .telemetry.gamelog import StarCitizenGameLogWatcher
from .telemetry.grpc_bridge import StarCitizenGrpcBridge
from .telemetry.keybinds import dispatch_keybind_to_starcitizen, get_actionmaps_profile, is_global_ptt_pressed
from .telemetry.models import TelemetryTriggerEvent
from .telemetry.sandbox_ops import (
    COCKPIT_VOICE_MACROS,
    FixerSandboxManager,
    QuantumBridgeRadio,
    calculate_crew_payout_split,
    execute_cockpit_macro,
)
from .telemetry.simulator import TelemetrySimulator
from .telemetry.tactical import analyze_combat_threat, analyze_mining_rock, plan_quantum_route
from .telemetry.timers import QuantaniumTimerManager, calculate_klescher_parole
from .telemetry.triggers import TriggerEngine, _friend_naming_mode
from .voice.tts import VoiceEngine


class ChatRequest(BaseModel):
    message: str


class SpeakRequest(BaseModel):
    text: str
    voice_id: str | None = None


class MemoryCreateRequest(BaseModel):
    content: str
    domain: str = "episodic"
    truth_class: str = "user_claim"
    scope: str = "private"


class ActionRequest(BaseModel):
    action_id: str
    confirmed: bool = False


class ConfirmRequest(BaseModel):
    token: str
    approve: bool = True


class ScenarioRequest(BaseModel):
    scenario: str


class PersonaInterviewRequest(BaseModel):
    ai_name: str = "Aether"
    pilot_name: str = "Commander"
    tone: str = ""
    verbosity: str = ""
    question_style: str = ""
    humor_style: str = ""
    custom_rules: str = ""


class SpotifyActionRequest(BaseModel):
    command: str
    query: str = ""
    media_type: str = "track"
    volume_pct: int | None = None
    dry_run: bool = False


class GameLinkTestRequest(BaseModel):
    state: str = "auto"  # auto | red | yellow | green


class MoodSetRequest(BaseModel):
    mood: str = "CALM"


class LobbyCreateRequest(BaseModel):
    relay_url: str | None = None


class LobbyJoinRequest(BaseModel):
    invite_code: str
    relay_url: str | None = None


class ClockUpdateRequest(BaseModel):
    mode: str = "system"
    utc_offset_hours: float | None = None
    set_time_hhmm: str | None = None
    target_windows_os: bool = False


class PersonaSlidersRequest(BaseModel):
    humor_pct: int | None = None
    honesty_pct: int | None = None
    sass_pct: int | None = None
    skepticism_pct: int | None = None
    verbosity_pct: int | None = None
    loyalty_pct: int | None = None
    reroll_random: bool = False


class TimerManageRequest(BaseModel):
    action: str = "list"
    scu: float = 32.0
    station: str = "CRU-L1"
    ore_name: str = "Quantanium"
    method: str = "Dinyx Solventation"
    duration_minutes: float = 60.0


class MiningCalcRequest(BaseModel):
    ore_name: str = "Quantanium"
    mass: float = 7500.0
    resistance_pct: float = 35.0
    instability: float = 6.0
    composition_pct: float = 28.0
    ship_type: str = "Prospector"


class LogbookEntryRequest(BaseModel):
    category: str = "note"
    summary: str
    auec_delta: int = 0
    scu: float = 0.0
    location: str = ""


class KosUpsertRequest(BaseModel):
    handle: str
    reason: str = "Hostile engagement"
    threat_level: str = "KOS"
    last_ship: str = ""
    last_zone: str = ""


class KosRemoveRequest(BaseModel):
    handle: str


class FixerActionRequest(BaseModel):
    action: str = "generate"
    style: str = "auto"


class CrewSplitRequest(BaseModel):
    gross_revenue_auec: int
    upfront_cost_auec: int = 0
    crew_handles: list[str] | None = None
    captain_hull_bonus_pct: float = 0.0


class MacroExecuteRequest(BaseModel):
    macro: str = "red_alert"


class KlescherCalcRequest(BaseModel):
    sentence_hours: float = 0.0
    sentence_minutes: float = 45.0
    current_merits: int = 0


class AsopClaimRequest(BaseModel):
    action: str = "start"
    ship_name: str = ""
    expedited: bool = False


class RadioNextRequest(BaseModel):
    mode: str = "trivia"
    guess: str = ""


class LauncherPingRequest(BaseModel):
    provider: str | None = None
    model: str | None = None
    api_key_override: str | None = None


class LauncherBrowseFolderRequest(BaseModel):
    initial_dir: str = ""


class LauncherInstallRequest(BaseModel):
    target_dir: str
    portable_data_in_install_dir: bool = True
    create_desktop_shortcut: bool = True
    create_start_menu_shortcut: bool = True
    register_windows_app: bool = True


class LauncherOpenFolderRequest(BaseModel):
    path: str


class ConfigUpdateRequest(BaseModel):
    llm_provider: str | None = None
    player2_base_url: str | None = None
    player2_mcp_url: str | None = None
    player2_game_key: str | None = None
    player2_model: str | None = None
    openrouter_api_key: str | None = None
    openrouter_model: str | None = None
    tts_provider: str | None = None
    elevenlabs_voice_id: str | None = None
    elevenlabs_model_id: str | None = None
    elevenlabs_api_key: str | None = None
    spotify_client_id: str | None = None
    spotify_redirect_uri: str | None = None
    telemetry_mode: str | None = None
    grpc_target: str | None = None
    star_citizen_exe_path: str | None = None
    proactive_alerts_enabled: bool | None = None
    tts_enabled: bool | None = None
    wake_word_enabled: bool | None = None
    pilot_callsign: str | None = None
    ship_name: str | None = None
    orb_style: str | None = None
    gamelog_enabled: bool | None = None
    keybind_bridge_enabled: bool | None = None
    global_ptt_enabled: bool | None = None
    global_ptt_key: str | None = None
    show_launcher_on_startup: bool | None = None


API_DOC_PATH = resolve_resource_path("docs/STAR_CITIZEN_AND_AETHER_API.md")


class AetherRuntime:
    def __init__(self) -> None:
        self.config = AetherConfig.load_or_default()
        self.store = MemoryStore(self.config.db_path)
        self.store.sync_api_reference_doc(API_DOC_PATH)
        self.compiler = PromptCompiler(self.store)
        self.executor = ActionExecutor(self.store)
        self.simulator = TelemetrySimulator()
        self.grpc_bridge = StarCitizenGrpcBridge(
            self.config.grpc_target,
            exe_path=self.config.star_citizen_exe_path,
        )
        self.triggers = TriggerEngine(cooldown_seconds=18.0)
        self.gamelog = StarCitizenGameLogWatcher(
            self.config.star_citizen_exe_path,
            kos_lookup=self.store.check_kos_handle,
        )
        if self.config.gamelog_enabled:
            self.gamelog.bootstrap_from_tail()
        self.keybind_profile = get_actionmaps_profile(self.config.star_citizen_exe_path)
        self.timers = QuantaniumTimerManager()
        self.fixer = FixerSandboxManager()
        self.radio = QuantumBridgeRadio()
        self._recent_kos_alert_handle: str = ""
        self._seen_peer_kos: set[str] = set()
        self.uex = UexTradeAdvisor()
        self.rate_limiter = SlidingWindowRateLimiter(max_calls=45, window_sec=60.0)
        self.spotify = SpotifyConnector(self.config)
        self.voice = VoiceEngine(self.config)
        self.llm = LLMRouter(
            self.config,
            self.store,
            self.executor,
            spotify=self.spotify,
            voice=self.voice,
            timers=self.timers,
            uex=self.uex,
            fixer=self.fixer,
            radio=self.radio,
            crew_provider=lambda: list(self.gamelog.aboard_crew),
            kos_broadcast_hook=self._stage_kos_for_squad,
        )
        self.lobby_hub = EncryptedLobbyRelayHub()
        self.lobby_client = EncryptedLobbyClient(
            get_local_packet=self._build_local_squad_packet,
            on_peer_state=self._on_encrypted_peer_state,
        )

        self.recent_history: list[dict[str, str]] = []
        self._turns_since_distill: int = 0
        self.current_mood: str = "CALM"
        self._personality_cache: list[str] = [m["content"] for m in self.store.list_personality_memories(limit=24)]
        self._personality_cache_at: float = time.time()
        self.ui_clients: set[WebSocket] = set()
        self._telemetry_task: asyncio.Task[None] | None = None
        self._heartbeat_task: asyncio.Task[None] | None = None
        self._game_link_task: asyncio.Task[None] | None = None
        self._followup_task: asyncio.Task[None] | None = None
        self._clock_cache: dict[str, Any] = self.config.current_clock_info()
        self._clock_cache_at: float = time.time()
        self._prev_global_ptt: bool = False
        self.last_calibration: dict[str, Any] | None = None

        self.executor.set_dispatch_handler(self._dispatch_game_action)
        self.executor.set_model_switch_handler(self._apply_confirmed_model_switch)

    def _apply_confirmed_model_switch(self, params: dict[str, Any]) -> tuple[bool, str]:
        """Execute a human-confirmed LLM model switch (ONLY reachable after Safety Gate approval)."""
        prov = str(params.get("provider") or "openrouter").lower()
        mid = str(params.get("model_id") or "").strip()
        mname = str(params.get("model_name") or mid).strip()

        if prov == "openrouter":
            if not mid:
                return False, "Missing OpenRouter model ID."
            self.config.openrouter_model = mid
            if self.config.openrouter_api_key:
                self.config.llm_provider = "openrouter"
                note = f"Confirmed! Switched active LLM brain to {mname} ({mid}) on OpenRouter."
            else:
                note = (
                    f"Confirmed! Staged OpenRouter model {mname} ({mid}). "
                    "Connect your OpenRouter key or 1-click OAuth PKCE in Config to route live traffic through OpenRouter."
                )
        elif prov == "player2":
            self.config.player2_model = mid
            self.config.llm_provider = "player2"
            note = f"Confirmed! Switched Player2 model to {mname or 'Player2 Default'}."
        else:
            return False, f"Unsupported provider '{prov}'."

        self.config.save_to_disk()
        return True, note

    def _build_local_squad_packet(self, peer_id: str) -> SquadStatePacket:
        """Export strictly numeric/enum Star Citizen game state for encrypted lobby sharing (ZERO chat/persona)."""
        s = self.simulator.ship
        min_sh = min(s.shields.front, s.shields.back, s.shields.left, s.shields.right)
        status = (
            "DISTRESS"
            if (s.under_fire or s.incoming_missiles or s.vitals.health_pct < 30.0)
            else ("QUANTUM" if (s.master_mode == "NAV" or s.quantum_spooling or s.in_quantum) else "PATROL")
        )
        return SquadStatePacket(
            peer_id=peer_id,
            callsign=self.config.pilot_callsign or "CMDR-01",
            pilot_name=self.config.persona.pilot_name or "Pilot",
            ship_name=self.config.ship_name or "Star Citizen Vessel",
            ship_class="Multi-Crew",
            squad="Lobby",
            role="PILOT",
            planet=s.planet,
            zone=s.zone,
            shields_pct=round(min_sh, 1),
            hull_pct=round(s.hull_pct, 1),
            fuel_pct=round(s.hydrogen_fuel_pct, 1),
            ammo_pct=round(s.ammo_pct, 1),
            health_pct=round(s.vitals.health_pct, 1),
            oxygen_pct=round(s.vitals.oxygen_pct, 1),
            master_mode=s.master_mode,
            status=status,
            under_fire=s.under_fire,
            radar_locked=bool(s.radar_locks),
            incoming_missile=bool(s.incoming_missiles),
            incapacitated=s.vitals.health_pct <= 0.0,
            shard_id=self.gamelog.detected_shard or "",
            kos_alert_handle=self._recent_kos_alert_handle,
        )

    def _stage_kos_for_squad(self, handle: str) -> None:
        self._recent_kos_alert_handle = (handle or "")[:32]

    def _on_encrypted_peer_state(self, pkt: SquadStatePacket) -> None:
        """Ingest a decrypted, schema-verified buddy game-state packet into our live 3D fleet & TriggerEngine."""
        payload = pkt.model_dump()
        payload["relay_source"] = "encrypted_lobby"
        self.simulator.upsert_relay_ally(payload)
        if pkt.kos_alert_handle and pkt.kos_alert_handle.lower() not in self._seen_peer_kos:
            self._seen_peer_kos.add(pkt.kos_alert_handle.lower())
            try:
                self.store.upsert_kos_entry(
                    handle=pkt.kos_alert_handle,
                    reason=f"Flagged via Encrypted Squad Lobby by {pkt.callsign}",
                    threat_level="KOS",
                    last_zone=pkt.zone,
                    added_by=f"squad:{pkt.callsign}",
                )
            except ValueError:
                pass

    def _dispatch_game_action(self, action_id: str, params: dict[str, Any]) -> tuple[bool, str]:
        if self.config.telemetry_mode == "grpc":
            ok, msg = self.grpc_bridge.dispatch_action(action_id, params)
        else:
            ok, msg = self.simulator.apply_action(action_id, params)
        if self.config.keybind_bridge_enabled:
            kb_ok, kb_msg = dispatch_keybind_to_starcitizen(action_id, profile=self.keybind_profile)
            msg = f"{msg} | Keybind: {kb_msg}"
            ok = ok or kb_ok
        return ok, msg

    async def start_background_tasks(self) -> None:
        self._telemetry_task = asyncio.create_task(self._telemetry_loop())
        self._heartbeat_task = asyncio.create_task(self._player2_heartbeat_loop())
        self._game_link_task = asyncio.create_task(self._game_link_loop())
        self._followup_task = asyncio.create_task(self._autonomous_followup_loop())
        # Kick off one quiet background embedding pass so seeded memories get dense Player2 vectors
        asyncio.create_task(self._background_embed_pass())

    async def _background_embed_pass(self) -> None:
        try:
            await self.store.embed_pending_via_player2(
                self.config.player2_base_url,
                self.config.player2_game_key,
            )
        except Exception:
            pass

    async def _background_distill_episode(self, turns_snapshot: list[dict[str, str]]) -> None:
        try:
            prose = await self.llm.distill_episode_prose(turns_snapshot)
            if prose:
                self.store.add_memory(
                    content=prose,
                    domain="episodic",
                    truth_class="model_summary",
                    provenance="auto_episode_distiller",
                    scope="private",
                )
            await self._background_embed_pass()
        except Exception:
            pass

    async def stop_background_tasks(self) -> None:
        await self.lobby_client.leave_lobby()
        for task in (self._telemetry_task, self._heartbeat_task, self._game_link_task, self._followup_task):
            if task:
                task.cancel()
                try:
                    await task
                except asyncio.CancelledError:
                    pass

    def _format_friend_followup(self, inc: dict[str, Any]) -> str:
        """Build a natural time-aware check-in about a buddy's past crisis (respecting friend naming mode!)."""
        pilot = self.config.persona.pilot_name
        elapsed_min = max(1, int((time.time() - float(inc["occurred_at"])) / 60))
        if elapsed_min >= 90:
            hrs = round(elapsed_min / 60.0, 1)
            time_phrase = f"about {hrs:g} hours"
        elif elapsed_min >= 45:
            time_phrase = "about an hour"
        else:
            time_phrase = f"about {elapsed_min} minutes"

        naming_mode = _friend_naming_mode(self._personality_cache)
        fname = str(inc.get("friend_name") or "your wingman")
        sname = str(inc.get("ship_name") or "their ship")
        if naming_mode == "ship":
            who = f"the {sname}"
        elif naming_mode == "both":
            who = f"{fname} in the {sname}"
        else:
            who = fname

        itype = str(inc.get("incident_type") or "")
        zone = str(inc.get("zone") or "out there")
        if itype == "ALLY_INCAPACITATED":
            what = f"{who} went down over at {zone}"
        elif itype == "ALLY_CRITICAL":
            what = f"{who}'s hull went critical over at {zone}"
        elif itype == "ALLY_OUT_OF_AMMO":
            what = f"{who} ran dry on ammo near {zone}"
        elif itype == "ALLY_INCOMING_MISSILE":
            what = f"{who} had missiles inbound at {zone}"
        else:
            what = f"{who} was taking heavy fire near {zone}"

        return f"Hey {pilot}, it's been {time_phrase} since {what} — did you ever go save {who}, or what happened?"

    async def emit_friend_followup(self, inc: dict[str, Any]) -> dict[str, Any]:
        """Mark incident followed up, record episodic note, and broadcast proactive speech event."""
        self.store.mark_incident_followed_up(inc["id"])
        msg = self._format_friend_followup(inc)
        self.store.add_memory(
            content=f"I checked in with {self.config.persona.pilot_name} about {inc['friend_name']}: {msg}",
            domain="episodic",
            truth_class="firsthand_observation",
            provenance="autonomous_followup",
            scope="private",
        )
        evt = {
            "event_id": f"fup_{int(time.time() * 1000)}_{inc['id'][-4:]}",
            "event_type": "PROACTIVE_FOLLOWUP",
            "severity": "INFO",
            "summary": msg,
            "mood": "CURIOUS",
            "data": inc,
        }
        await self.broadcast({"type": "proactive_followup", "event": evt})
        return evt

    async def _autonomous_followup_loop(self) -> None:
        """Proactively follow up on past buddy emergencies during calm flight (every 30s)."""
        await asyncio.sleep(15.0)
        while True:
            try:
                if (
                    self.config.proactive_alerts_enabled
                    and self.simulator.ship.alert_level == "NOMINAL"
                    and self.ui_clients
                ):
                    due = self.store.list_due_friend_followups(min_age_seconds=1800.0)
                    if due:
                        await self.emit_friend_followup(due[0])
            except Exception:
                pass
            await asyncio.sleep(30.0)

    async def _game_link_loop(self) -> None:
        """Continuously watch for StarCitizen.exe & local gRPC API (127.0.0.1:2942) every 2.5s."""
        while True:
            try:
                info = await asyncio.to_thread(self.grpc_bridge.refresh_game_link)
                await self.broadcast({"type": "game_link_update", "game_link": info})
            except Exception:
                pass
            await asyncio.sleep(2.5)

    async def _player2_heartbeat_loop(self) -> None:
        """Official Player2 API requirement: ping GET /v1/health with player2-game-key every 60 seconds."""
        while True:
            hb = await self.voice.send_player2_heartbeat()
            await self.broadcast({"type": "player2_heartbeat", "heartbeat": hb})
            await asyncio.sleep(60.0)

    async def _telemetry_loop(self) -> None:
        while True:
            ship, fleet = self.simulator.step()
            now = time.time()
            if now - self._personality_cache_at >= 2.0:
                self._personality_cache = [m["content"] for m in self.store.list_personality_memories(limit=24)]
                self._personality_cache_at = now

            extra_events: list[TelemetryTriggerEvent] = []
            if now - self._clock_cache_at >= 1.0:
                self._clock_cache = self.config.current_clock_info()
                self._clock_cache_at = now
                if self.config.gamelog_enabled:
                    for gl_ev in self.gamelog.poll_new_events():
                        if gl_ev["kind"] == "LOCATION_CHANGED":
                            self.simulator.ship.planet = gl_ev["planet"]
                            self.simulator.ship.zone = gl_ev["zone"]
                            self.simulator.ship.in_quantum = False
                            fix_adv = self.fixer.check_location_progress(gl_ev["zone"], gl_ev["planet"])
                            if fix_adv and self.config.proactive_alerts_enabled:
                                extra_events.append(
                                    TelemetryTriggerEvent(
                                        event_id=f"fix_{int(now * 1000)}",
                                        event_type=fix_adv["kind"],
                                        severity="INFO",
                                        summary=fix_adv["summary"],
                                        data=fix_adv,
                                    )
                                )
                        elif gl_ev["kind"] == "SHIP_DETECTED":
                            self.config.ship_name = gl_ev["ship_name"]
                        elif gl_ev["kind"] in {"QUANTUM_ENGAGED", "QUANTUM_ARRIVED"}:
                            self.simulator.ship.in_quantum = bool(gl_ev.get("in_quantum"))
                        elif gl_ev["kind"] == "PLAYER_DEATH":
                            d_zone = str(gl_ev.get("zone") or self.simulator.ship.zone)
                            d_killer = str(gl_ev.get("killer") or "Unknown")
                            aut_kind = str(gl_ev.get("autopsy_kind") or "COMBAT")
                            self.store.add_memory(
                                content=f"Last recorded pilot death & corpse marker: [{aut_kind}] downed at {d_zone} by {d_killer}.",
                                domain="episodic",
                                truth_class="authoritative_telemetry",
                                provenance="gamelog_blackbox",
                                semantic_key="fact.last_death_marker",
                                confidence=1.0,
                            )
                            self.store.add_pilot_log_entry(
                                category="death",
                                summary=f"[{aut_kind}] Downed by {d_killer} — corpse marker at {d_zone}",
                                auec_delta=0,
                                location=d_zone,
                            )
                            if bool(gl_ev.get("is_player_killer")) and gl_ev.get("raw_killer"):
                                try:
                                    self.store.upsert_kos_entry(
                                        handle=str(gl_ev["raw_killer"]),
                                        reason=f"PvP kill on you at {d_zone}",
                                        threat_level="KOS",
                                        last_zone=d_zone,
                                        added_by="gamelog_autopsy",
                                    )
                                    self._stage_kos_for_squad(str(gl_ev["raw_killer"]))
                                except ValueError:
                                    pass
                        if self.config.proactive_alerts_enabled:
                            crit_kinds = {"PLAYER_DEATH", "SERVER_STALL_DETECTED", "KOS_STOWAWAY_ALERT", "KOS_CONTACT_ALERT"}
                            extra_events.append(
                                TelemetryTriggerEvent(
                                    event_id=f"gl_{int(now * 1000)}_{gl_ev['kind'][:4]}",
                                    event_type=gl_ev["kind"],
                                    severity="CRITICAL" if gl_ev["kind"] in crit_kinds else "INFO",
                                    summary=gl_ev["summary"],
                                    data=gl_ev,
                                )
                            )
                for qt_ev in self.timers.poll_alerts():
                    if self.config.proactive_alerts_enabled:
                        extra_events.append(
                            TelemetryTriggerEvent(
                                event_id=qt_ev["event_id"],
                                event_type=qt_ev["event_type"],
                                severity=qt_ev["severity"],
                                summary=qt_ev["summary"],
                                data={"timer": "quantanium"},
                            )
                        )
                for rjob in self.store.pop_due_refinery_jobs():
                    if self.config.proactive_alerts_enabled:
                        extra_events.append(
                            TelemetryTriggerEvent(
                                event_id=f"refdone_{rjob['id']}",
                                event_type="REFINERY_READY",
                                severity="INFO",
                                summary=(
                                    f"Refinery order complete at {rjob['station']}, {self.config.persona.pilot_name} — "
                                    f"your {float(rjob['scu']):.0f} SCU of refined {rjob['ore_name']} is ready for cargo pickup."
                                ),
                                data=rjob,
                            )
                        )

            if self.config.global_ptt_enabled and self.ui_clients:
                pressed = is_global_ptt_pressed(self.config.global_ptt_key)
                if pressed != self._prev_global_ptt:
                    self._prev_global_ptt = pressed
                    await self.broadcast({"type": "global_ptt", "pressed": pressed})

            events = (
                self.triggers.evaluate(
                    ship,
                    fleet,
                    personality_memories=self._personality_cache,
                    persona_tone=self.config.persona.tone,
                    pilot_name=self.config.persona.pilot_name,
                )
                if self.config.proactive_alerts_enabled
                else []
            )
            if extra_events:
                events.extend(extra_events)

            if events:
                for ev in events:
                    self.store.add_memory(
                        content=f"Telemetry Alert [{ev.event_type}]: {ev.summary}",
                        domain="episodic",
                        truth_class="authoritative_telemetry",
                        provenance="trigger_engine",
                        scope="private",
                        semantic_key=f"alert.{ev.event_type}.{int(ev.timestamp)}",
                        confidence=1.0,
                    )
                    if ev.event_type.startswith("ALLY_"):
                        self.store.record_friend_incident(
                            friend_name=str(ev.data.get("callsign") or "Ally"),
                            ship_name=str(ev.data.get("ship") or "Unknown Ship"),
                            incident_type=ev.event_type,
                            zone=str(ev.data.get("zone") or ship.zone),
                            summary=ev.summary,
                        )

            packet = {
                "type": "telemetry_frame",
                "ship": ship.model_dump(),
                "fleet": [a.model_dump() for a in fleet],
                "events": [e.model_dump() for e in events],
                "pending_confirmations": self.executor.list_pending(),
                "heartbeat": self.voice.heartbeat_state,
                "game_link": self.grpc_bridge.game_link_state,
                "clock": self._clock_cache,
                "quantanium_timer": self.timers.status_dict(),
                "asop_claims": self.timers.list_asop_claims(),
                "server_stall": self.gamelog.status_dict()["server_stall"],
                "last_death": self.gamelog.last_death,
                "local_shard": self.gamelog.detected_shard,
                "mood": self.current_mood,
                "grpc_status": {
                    "mode": self.config.telemetry_mode,
                    "target": self.config.grpc_target,
                    "connected": self.grpc_bridge.connected,
                },
            }
            await self.broadcast(packet)
            await asyncio.sleep(0.06)

    async def broadcast(self, payload: dict[str, Any]) -> None:
        if not self.ui_clients:
            return
        raw = json.dumps(payload)
        dead: list[WebSocket] = []
        for ws in list(self.ui_clients):
            try:
                await ws.send_text(raw)
            except Exception:
                dead.append(ws)
        for ws in dead:
            self.ui_clients.discard(ws)

    async def run_calibration(self) -> dict[str, Any]:
        """Execute real live startup calibration checks and broadcast progress to UI."""
        started = time.time()
        steps: list[dict[str, Any]] = []

        async def emit_step(step_id: str, label: str, status: str, detail: str, progress: int) -> None:
            item = {
                "id": step_id,
                "label": label,
                "status": status,
                "detail": detail,
                "progress": progress,
                "timestamp": time.time(),
            }
            for idx, existing in enumerate(steps):
                if existing["id"] == step_id:
                    steps[idx] = item
                    break
            else:
                steps.append(item)
            await self.broadcast({"type": "calibration_progress", "step": item, "steps": steps})

        await emit_step("player2", "Player2 Neural Link, Heartbeat & MCP", "RUNNING", "Sending heartbeat ping & probing MCP...", 15)
        p2 = await self.voice.probe_player2()
        if p2["api_online"]:
            p2_detail = (
                f"Player2 v{p2['client_version']} (Mod {self.config.player2_game_key[:8]}..., "
                f"Heartbeat #{p2['heartbeat']['count']}, {p2['joules']} Joules) | MCP: {p2['mcp_server'] or 'offline'}"
            )
            await emit_step("player2", "Player2 Neural Link, Heartbeat & MCP", "OK", p2_detail, 30)
        else:
            await emit_step(
                "player2",
                "Player2 Neural Link, Heartbeat & MCP",
                "WARN",
                f"Player2 unreachable at {self.config.player2_base_url} (fallback active)",
                30,
            )
        await asyncio.sleep(0.3)

        await emit_step("voice", "ElevenLabs Voice Matrix", "RUNNING", "Verifying ElevenLabs vocal profiles...", 45)
        v_res = await self.voice.list_voices()
        voices = v_res.get("voices", [])
        selected_voice = next((v for v in voices if v["voice_id"] == self.config.elevenlabs_voice_id), None)
        voice_name = selected_voice["display_name"] if selected_voice else self.config.elevenlabs_voice_id[:12]
        if v_res.get("account_connected") and voices:
            await emit_step(
                "voice",
                "ElevenLabs Voice Matrix",
                "OK",
                f"Voice '{voice_name}' ready via {self.config.tts_provider} ({len(voices)} voices)",
                55,
            )
        else:
            await emit_step(
                "voice",
                "ElevenLabs Voice Matrix",
                "WARN",
                v_res.get("note", "ElevenLabs unavailable; browser speech fallback ready"),
                55,
            )
        await asyncio.sleep(0.3)

        await emit_step("rag", "SPEC-912 SQLite RAG & Persona Matrix", "RUNNING", "Verifying FTS5 BM25 + 512d index & persistent soul...", 70)
        p = self.config.persona
        born_now = False
        if not p.seed_locked:
            p.roll_birth_personality()
            self.config.save_to_disk()
            self.store.add_memory(
                content=(
                    f"My permanent core personality was initialized as '{p.archetype}': {p.tone}. "
                    f"Quirk: {p.quirk} (TARS Settings: Humor {p.humor_pct}%, Honesty {p.honesty_pct}%, Sass {p.sass_pct}%, Skepticism {p.skepticism_pct}%)."
                ),
                domain="personality",
                truth_class="firsthand_observation",
                provenance="birth_calibration",
                semantic_key="persona.birth_seed",
            )
            self._personality_cache = [m["content"] for m in self.store.list_personality_memories(limit=24)]
            born_now = True

        mem_count = len(self.store.list_memories(limit=500))
        audit_count = len(self.store.list_security_audit(limit=50))
        probe_hits = self.store.hybrid_search("Stanton Master Modes", top_k=2)
        soul_tag = f"{'BORN: ' if born_now else ''}{p.archetype or p.ai_name} (Humor {p.humor_pct}% · Honesty {p.honesty_pct}%)"
        await emit_step(
            "rag",
            "SPEC-912 SQLite RAG & Persona Matrix",
            "OK",
            f"{mem_count} memories + {self.store.codex.count()} locked Codex | {soul_tag}",
            78,
        )
        await asyncio.sleep(0.3)

        await emit_step("telemetry", "Ship Telemetry & Fleet C2", "RUNNING", "Probing Star Citizen gRPC 127.0.0.1:2942...", 88)
        grpc_info = self.grpc_bridge.status_dict()
        ship = self.simulator.ship
        fleet = list(self.simulator.allies.values())
        min_shield = min(ship.shields.front, ship.shields.back, ship.shields.left, ship.shields.right)
        tel_status = "OK" if ship.alert_level == "NOMINAL" else "WARN"
        link_label = "LIVE gRPC 127.0.0.1:2942" if grpc_info["port_open"] else "17Hz Simulator Standby (SC gRPC offline)"
        await emit_step(
            "telemetry",
            "Ship Telemetry & Fleet C2",
            tel_status,
            f"{link_label} | {ship.zone} | Mode {ship.master_mode} | Shields {min_shield:.0f}% | H2 {ship.hydrogen_fuel_pct:.0f}% | Fleet {len(fleet)} ships",
            92,
        )
        await asyncio.sleep(0.25)

        await emit_step("ready", "Final Readiness Synthesis", "RUNNING", "Synthesizing live ship readiness briefing...", 96)
        diagnostics = {
            "player2": p2,
            "voice_name": voice_name,
            "tts_provider": self.config.tts_provider,
            "memory_count": mem_count,
            "grpc_port_open": grpc_info["port_open"],
            "telemetry_mode": self.config.telemetry_mode,
            "fleet_count": len(fleet),
            "min_shield_pct": round(min_shield, 1),
            "ship": {
                "zone": ship.zone,
                "master_mode": ship.master_mode,
                "hydrogen_fuel_pct": round(ship.hydrogen_fuel_pct, 1),
                "quantum_fuel_pct": round(ship.quantum_fuel_pct, 1),
                "alert_level": ship.alert_level,
                "landing_gear_down": ship.landing_gear_down,
            },
        }
        briefing_text, briefing_provider = await self.llm.generate_calibration_briefing(diagnostics)
        overall_ok = ship.alert_level == "NOMINAL"
        await emit_step(
            "ready",
            "Final Readiness Synthesis",
            "OK" if overall_ok else "WARN",
            f"All checks complete ({time.time() - started:.1f}s) via {briefing_provider}",
            100,
        )

        result = {
            "status": "ALL_SYSTEMS_GREEN" if overall_ok else ship.alert_level,
            "briefing": briefing_text,
            "provider_used": briefing_provider,
            "duration_sec": round(time.time() - started, 2),
            "steps": steps,
            "diagnostics": diagnostics,
        }
        self.last_calibration = result
        await self.broadcast({"type": "calibration_complete", "result": result})
        return result


runtime = AetherRuntime()


@asynccontextmanager
async def lifespan(_app: FastAPI):
    await runtime.start_background_tasks()
    yield
    await runtime.stop_background_tasks()


app = FastAPI(
    title="AETHER — Star Citizen AI Companion & Holographic C2 Backend",
    version="0.4.0",
    lifespan=lifespan,
)

app.add_middleware(
    CORSMiddleware,
    allow_origins=list(ALLOWED_LOCAL_ORIGINS),
    allow_credentials=False,
    allow_methods=["GET", "POST", "OPTIONS"],
    allow_headers=["Content-Type", "X-Aether-Client"],
)


@app.middleware("http")
async def enforce_localhost_origin_csrf_guard(request: Request, call_next):
    """Block cross-origin browser CSRF attacks against 127.0.0.1:8785 from untrusted external websites."""
    origin = request.headers.get("origin")
    if origin and not is_allowed_browser_origin(origin):
        return JSONResponse(
            status_code=403,
            content={"error": "Cross-origin browser request blocked by AETHER localhost CSRF guard."},
        )
    return await call_next(request)


@app.get("/api/health")
def health() -> dict[str, Any]:
    return {
        "name": "AETHER",
        "version": "0.3.0",
        "ai_name": runtime.config.persona.ai_name,
        "pilot_name": runtime.config.persona.pilot_name,
        "llm_provider": runtime.config.llm_provider,
        "tts_provider": runtime.config.tts_provider,
        "telemetry_mode": runtime.config.telemetry_mode,
        "heartbeat": runtime.voice.heartbeat_state,
        "grpc": runtime.grpc_bridge.status_dict(),
        "clock": runtime.config.current_clock_info(),
        "codex_count": runtime.store.codex.count(),
        "memory_count": len(runtime.store.list_memories(limit=500)),
        "fleet_count": len(runtime.simulator.allies),
    }


@app.get("/api/player2/status")
async def player2_status() -> dict[str, Any]:
    return await runtime.voice.probe_player2()


@app.post("/api/player2/heartbeat")
async def trigger_heartbeat() -> dict[str, Any]:
    return await runtime.voice.send_player2_heartbeat()


@app.get("/api/llm/models")
async def llm_models(
    provider: str | None = None,
    tag: str | None = None,
    q: str | None = None,
    refresh: bool = False,
) -> dict[str, Any]:
    prov = (provider or runtime.config.llm_provider).lower()
    models = await runtime.llm.list_models(prov, force_refresh=refresh)
    total = len(models)
    if tag and tag.strip():
        t_clean = tag.strip().lower()
        models = [m for m in models if t_clean in (m.get("tags") or [])]
    if q and q.strip():
        q_low = q.strip().lower()
        models = [
            m
            for m in models
            if q_low in m.get("id", "").lower()
            or q_low in m.get("name", "").lower()
            or q_low in m.get("detail", "").lower()
            or any(q_low in tg for tg in (m.get("tags") or []))
        ]
    selected = runtime.config.player2_model if prov == "player2" else runtime.config.openrouter_model
    return {
        "provider": prov,
        "selected_model": selected,
        "total_count": total,
        "filtered_count": len(models),
        "available_tags": list(ALL_KNOWN_TAGS),
        "models": models,
    }


@app.get("/api/llm/openrouter/status")
async def openrouter_key_status() -> dict[str, Any]:
    return await runtime.llm.catalog.probe_key_status()


@app.get("/api/llm/openrouter/auth/start")
def openrouter_oauth_start(request: Request) -> dict[str, Any]:
    cb = f"{str(request.base_url).rstrip('/')}/api/llm/openrouter/callback"
    return runtime.llm.catalog.build_oauth_start_url(callback_base=cb)


@app.get("/api/llm/openrouter/callback", response_class=HTMLResponse)
async def openrouter_oauth_callback(code: str | None = None, state: str | None = None, error: str | None = None) -> str:
    if error or not code or not state:
        msg = f"OpenRouter OAuth login cancelled or missing parameters ({error or 'no code'})."
        return (
            "<html><body style='background:#040914;color:#fca5a5;font-family:Segoe UI,sans-serif;padding:40px;'>"
            f"<h2>AETHER // OpenRouter OAuth PKCE</h2><p>{msg}</p><p>You may close this tab.</p></body></html>"
        )
    ok, detail = await runtime.llm.catalog.exchange_oauth_code(code, state)
    if ok:
        await runtime.broadcast({"type": "ui_command", "command": {"type": "config_updated"}})
    color = "#6ee7b7" if ok else "#fca5a5"
    return (
        f"<html><body style='background:#040914;color:{color};font-family:Segoe UI,sans-serif;padding:40px;'>"
        f"<h2>AETHER // OpenRouter OAuth PKCE</h2><p>{detail}</p>"
        "<p style='color:#94a3b8'>You can close this tab and return to AETHER — your OpenRouter key is encrypted with Windows DPAPI!</p></body></html>"
    )


@app.get("/api/tts/elevenlabs/account")
async def elevenlabs_account_status() -> dict[str, Any]:
    return await runtime.voice.probe_elevenlabs_subscription()


@app.get("/api/tts/voices")
async def tts_voices(provider: str | None = None) -> dict[str, Any]:
    res = await runtime.voice.list_voices(provider)
    return {
        "tts_provider": res["provider"],
        "account_connected": res["account_connected"],
        "note": res.get("note"),
        "selected_voice_id": runtime.config.elevenlabs_voice_id,
        "voices": res["voices"],
    }


@app.post("/api/tts/speak")
async def tts_speak(req: SpeakRequest) -> Response:
    if not runtime.rate_limiter.allow("tts"):
        return JSONResponse(status_code=429, content={"error": "TTS spend rate limit exceeded (45/min)."})
    audio_bytes, provider_used = await runtime.voice.synthesize_mp3(req.text, voice_id=req.voice_id)
    if audio_bytes:
        return Response(
            content=audio_bytes,
            media_type="audio/mpeg",
            headers={"X-Aether-TTS-Provider": provider_used},
        )
    return Response(
        content=json.dumps({"fallback": True, "reason": provider_used}),
        media_type="application/json",
        status_code=503,
    )


@app.post("/api/stt/transcribe")
async def stt_transcribe(file: UploadFile = File(...)) -> dict[str, Any]:
    audio_bytes = await file.read(MAX_AUDIO_UPLOAD_BYTES + 1)
    if len(audio_bytes) > MAX_AUDIO_UPLOAD_BYTES:
        raise HTTPException(status_code=413, detail="Audio upload exceeds 10 MB safety limit.")
    return await runtime.voice.transcribe_audio(
        audio_bytes=audio_bytes,
        filename=file.filename or "speech.wav",
        content_type=file.content_type or "audio/wav",
    )


@app.post("/api/stt/p2/start")
async def stt_p2_start() -> dict[str, Any]:
    return await runtime.voice.start_native_stt(timeout_sec=30.0)


@app.post("/api/stt/p2/stop")
async def stt_p2_stop() -> dict[str, Any]:
    return await runtime.voice.stop_native_stt()


@app.post("/api/calibrate")
async def calibrate() -> dict[str, Any]:
    return await runtime.run_calibration()


@app.get("/api/persona")
def get_persona() -> dict[str, Any]:
    return runtime.config.persona.model_dump()


@app.post("/api/persona")
def save_persona(profile: PersonaProfile) -> dict[str, Any]:
    runtime.config.persona = profile
    runtime.config.save_to_disk()
    runtime.store.add_memory(
        content=f"Personality calibration updated: AI name={profile.ai_name}, Pilot={profile.pilot_name}, Tone={profile.tone}, Humor={profile.humor_style}.",
        domain="preference",
        truth_class="firsthand_observation",
        provenance="persona_calibration",
        semantic_key="persona.active_profile",
    )
    return runtime.config.persona.model_dump()


@app.post("/api/persona/interview/complete")
async def complete_persona_interview(req: PersonaInterviewRequest) -> dict[str, Any]:
    profile, greeting = await runtime.llm.synthesize_persona_from_interview(req.model_dump())
    runtime.config.persona = profile
    runtime.config.save_to_disk()
    runtime.store.add_memory(
        content=f"Personality interview completed: {profile.persona_summary} Rules: {profile.custom_rules}",
        domain="preference",
        truth_class="firsthand_observation",
        provenance="persona_interview",
        semantic_key="persona.active_profile",
    )
    return {"persona": profile.model_dump(), "greeting": greeting}


@app.get("/api/config")
async def get_config() -> dict[str, Any]:
    data = runtime.config.model_dump()
    data["openrouter_api_key_set"] = bool(data.pop("openrouter_api_key"))
    data["elevenlabs_api_key_set"] = bool(data.pop("elevenlabs_api_key"))
    data.pop("spotify_access_token", None)
    data.pop("spotify_refresh_token", None)
    data["spotify_status"] = runtime.spotify.status_dict()
    data["grpc_status"] = runtime.grpc_bridge.status_dict()
    data["game_link"] = runtime.grpc_bridge.game_link_state
    data["gamelog"] = runtime.gamelog.status_dict()
    data["keybinds"] = runtime.keybind_profile.status_dict(ptt_key=runtime.config.global_ptt_key)
    data["timers"] = {
        "quantanium": runtime.timers.status_dict(),
        "asop_claims": runtime.timers.list_asop_claims(),
        "refinery_jobs": runtime.store.list_refinery_jobs(include_completed=False),
    }
    data["fixer"] = runtime.fixer.status_dict()
    data["kos_count"] = len(runtime.store.list_kos_dossier(limit=200))
    data["clock"] = runtime.config.current_clock_info()
    data["codex_count"] = runtime.store.codex.count()
    data["mood"] = runtime.current_mood
    data["player2_status"] = await runtime.voice.probe_player2()
    return data


@app.get("/api/game-link")
async def get_game_link() -> dict[str, Any]:
    return await asyncio.to_thread(runtime.grpc_bridge.refresh_game_link)


@app.post("/api/game-link/test")
async def test_game_link(req: GameLinkTestRequest) -> dict[str, Any]:
    state = None if req.state.lower() == "auto" else req.state.lower()
    info = await asyncio.to_thread(runtime.grpc_bridge.set_test_override, state)
    await runtime.broadcast({"type": "game_link_update", "game_link": info})
    return info


@app.post("/api/mood")
async def set_mood(req: MoodSetRequest) -> dict[str, Any]:
    runtime.current_mood = (req.mood or "CALM").strip().upper()
    await runtime.broadcast({"type": "mood_update", "mood": runtime.current_mood})
    return {"mood": runtime.current_mood}


@app.get("/api/spotify/status")
def spotify_status() -> dict[str, Any]:
    return runtime.spotify.status_dict()


@app.get("/api/spotify/auth/start")
def spotify_auth_start() -> dict[str, Any]:
    return runtime.spotify.build_auth_url()


@app.get("/api/spotify/callback", response_class=HTMLResponse)
async def spotify_callback(code: str | None = None, state: str | None = None, error: str | None = None) -> str:
    if error or not code or not state:
        msg = f"Spotify authorization cancelled or failed ({error or 'missing parameters'})."
        return (
            "<html><body style='background:#040914;color:#fca5a5;font-family:Segoe UI,sans-serif;padding:40px;'>"
            f"<h2>AETHER // Spotify Connector</h2><p>{msg}</p><p>You may close this tab.</p></body></html>"
        )
    ok, detail = await runtime.spotify.exchange_code(code, state)
    color = "#6ee7b7" if ok else "#fca5a5"
    return (
        f"<html><body style='background:#040914;color:{color};font-family:Segoe UI,sans-serif;padding:40px;'>"
        f"<h2>AETHER // Spotify Connector</h2><p>{detail}</p>"
        "<p style='color:#94a3b8'>You can close this tab and return to AETHER — voice playback is ready!</p></body></html>"
    )


@app.post("/api/spotify/action")
async def spotify_action(req: SpotifyActionRequest) -> dict[str, Any]:
    ok, detail, meta = await runtime.spotify.execute_command(
        command=req.command,
        query=req.query,
        media_type=req.media_type,
        volume_pct=req.volume_pct,
        dry_run=req.dry_run,
    )
    return runtime.store.record_receipt(
        action_id=f"spotify:{req.command}",
        parameters=meta,
        status="CONFIRMED" if ok else "FAILED",
        reason=detail,
        source="ui_spotify",
    )


@app.post("/api/spotify/disconnect")
def spotify_disconnect() -> dict[str, Any]:
    runtime.spotify.disconnect()
    return runtime.spotify.status_dict()


@app.post("/api/config")
async def update_config(req: ConfigUpdateRequest) -> dict[str, Any]:
    updates = req.model_dump(exclude_none=True)
    # SSRF & Loopback Safeguard: local services must point strictly to loopback!
    for lb_key in ("player2_base_url", "player2_mcp_url", "grpc_target"):
        if lb_key in updates and not is_loopback_endpoint(str(updates[lb_key])):
            raise HTTPException(
                status_code=400,
                detail=f"{lb_key} must target loopback (127.0.0.1 or localhost) for SSRF & credential safety.",
            )
    if "orb_style" in updates and updates["orb_style"] not in VALID_ORB_STYLES:
        raise HTTPException(status_code=400, detail=f"Invalid orb_style '{updates['orb_style']}'.")

    for key, val in updates.items():
        if hasattr(runtime.config, key):
            setattr(runtime.config, key, val)
    if "grpc_target" in updates:
        runtime.grpc_bridge.target = runtime.config.grpc_target
    if "star_citizen_exe_path" in updates:
        runtime.grpc_bridge.set_configured_exe(runtime.config.star_citizen_exe_path)
        runtime.gamelog.configured_exe_path = runtime.config.star_citizen_exe_path
        runtime.gamelog.bootstrap_from_tail()
    runtime.config.save_to_disk()
    info = await asyncio.to_thread(runtime.grpc_bridge.refresh_game_link)
    await runtime.broadcast({"type": "game_link_update", "game_link": info})
    return await get_config()


def _finalize_chat_turn(compiled: Any, result: dict[str, Any]) -> None:
    """Commit conversation history, lossless 6-line archiving & off-path embedding/distillation."""
    runtime.recent_history.append({"role": "user", "content": compiled.user_message})
    runtime.recent_history.append({"role": "assistant", "content": result["reply"]})
    runtime._turns_since_distill += 2
    if any(m.get("domain") == "personality" for m in (result.get("saved_memories") or [])):
        runtime._personality_cache = [m["content"] for m in runtime.store.list_personality_memories(limit=24)]
        runtime._personality_cache_at = time.time()

    # Full-history Conversation RAG (aic_history.lua): archive trimmed turns instead of deleting!
    if len(runtime.recent_history) > 8:
        overflow = runtime.recent_history[:-8]
        runtime.recent_history = runtime.recent_history[-8:]
        runtime.store.archive_turns(overflow)

    # Automatic background prose memory distillation & dense embedding off the reply path (aic_memory.lua)
    if runtime._turns_since_distill >= 6:
        runtime._turns_since_distill = 0
        asyncio.create_task(runtime._background_distill_episode(list(runtime.recent_history[-6:])))
    else:
        asyncio.create_task(runtime._background_embed_pass())


_HUMAN_CONFIRM_RE = re.compile(
    r"^\s*(?:yes|yep|yeah|confirm|confirmed|approve|approved|do\s+it|switch\s+it|go\s+ahead|affirmative)"
    r"(?:\s+(?:switch|model|action|it|please|now|aether|commander))*\s*[.!]*\s*$",
    re.IGNORECASE,
)
_HUMAN_ABORT_RE = re.compile(
    r"^\s*(?:no|nope|abort|cancel|stop|don't|do\s+not|keep\s+current|never\s+mind)"
    r"(?:\s+(?:switch|model|action|it|please|aether))*\s*[.!]*\s*$",
    re.IGNORECASE,
)


async def _try_resolve_pending_from_human_turn(raw_msg: str) -> dict[str, Any] | None:
    """Deterministic Python confirmation handler for human voice/text ('Confirm' / 'Abort') when a gate token is waiting."""
    pending = runtime.executor.get_latest_pending()
    if not pending:
        return None
    approve: bool | None = None
    if _HUMAN_CONFIRM_RE.match(raw_msg or ""):
        approve = True
    elif _HUMAN_ABORT_RE.match(raw_msg or ""):
        approve = False
    if approve is None:
        return None

    rcpt = runtime.executor.confirm_pending(pending["token"], approve=approve)
    ui_cmds: list[dict[str, Any]] = []
    if str(rcpt.get("action_id", "")).startswith("switch_model:") and rcpt.get("status") == "CONFIRMED":
        cmd = {"type": "config_updated", "cmd_id": f"cmd_{int(time.time() * 1000)}"}
        ui_cmds.append(cmd)
        await runtime.broadcast({"type": "ui_command", "command": cmd})
    runtime.recent_history.append({"role": "user", "content": raw_msg})
    runtime.recent_history.append({"role": "assistant", "content": rcpt["reason"]})
    return {
        "reply": rcpt["reason"],
        "provider_used": "system_confirmation_gate",
        "mood": "HAPPY" if approve else "CALM",
        "receipts": [rcpt],
        "saved_memories": [],
        "ui_commands": ui_cmds,
        "injection_flagged": False,
        "injection_reasons": [],
        "retrieved_memories": [],
        "retrieved_history_count": 0,
        "pending_confirmations": runtime.executor.list_pending(),
    }


@app.post("/api/chat")
async def chat(req: ChatRequest) -> dict[str, Any]:
    if not runtime.rate_limiter.allow("chat"):
        raise HTTPException(status_code=429, detail="Chat rate limit exceeded (45/min).")
    direct_gate = await _try_resolve_pending_from_human_turn(req.message)
    if direct_gate is not None:
        return direct_gate
    ship_dict = runtime.simulator.ship.model_dump()
    fleet_list = [a.model_dump() for a in runtime.simulator.allies.values()]
    actions = runtime.executor.list_triggerable_actions()
    timers_str = runtime.timers.prompt_summary(runtime.store.list_refinery_jobs(include_completed=False))

    # Non-blocking fast RAG on hot reply path (<2 ms local BM25 + 512d RRF); dense Player2 vectors backfill in background!
    compiled = runtime.compiler.compile(
        user_utterance=req.message,
        telemetry_snapshot=ship_dict,
        fleet_snapshot=fleet_list,
        available_actions=actions,
        recent_history=runtime.recent_history,
        pilot_callsign=runtime.config.pilot_callsign,
        ship_name=runtime.config.ship_name,
        persona=runtime.config.persona,
        clock_info=runtime.config.current_clock_info(),
        timers_summary=timers_str,
        gamelog_info=runtime.gamelog.status_dict(),
    )

    result = await runtime.llm.respond(
        compiled=compiled,
        recent_history=runtime.recent_history,
        telemetry_snapshot=ship_dict,
        fleet_snapshot=fleet_list,
    )

    _finalize_chat_turn(compiled, result)
    if result.get("mood"):
        runtime.current_mood = str(result["mood"]).upper()
        await runtime.broadcast({"type": "mood_update", "mood": runtime.current_mood})

    for cmd in result.get("ui_commands") or []:
        cmd_stamped = {**cmd, "cmd_id": f"cmd_{int(time.time() * 1000)}_{id(cmd) % 10000}"}
        await runtime.broadcast({"type": "ui_command", "command": cmd_stamped})

    return {
        **result,
        "injection_flagged": compiled.injection_flagged,
        "injection_reasons": compiled.injection_reasons,
        "retrieved_memories": [
            {
                "id": m.id,
                "domain": m.domain,
                "truth_class": m.truth_class,
                "provenance": m.provenance,
                "content": m.content,
                "bm25_rank": m.bm25_rank,
                "vector_score": m.vector_score,
                "rrf_score": m.rrf_score,
            }
            for m in compiled.retrieved_memories
        ],
        "retrieved_history_count": len(compiled.retrieved_history),
        "pending_confirmations": runtime.executor.list_pending(),
    }


@app.post("/api/chat/stream")
async def chat_stream(req: ChatRequest) -> StreamingResponse:
    """Real-time SSE chat stream: instant token updates, first-sentence parallel ElevenLabs TTS,
    single-turn tool execution, and immediate WebSocket UI command broadcast."""
    if not runtime.rate_limiter.allow("chat"):
        raise HTTPException(status_code=429, detail="Chat rate limit exceeded (45/min).")
    direct_gate = await _try_resolve_pending_from_human_turn(req.message)
    if direct_gate is not None:
        async def _gate_gen():
            yield f"event: token\ndata: {json.dumps({'event': 'token', 'text': direct_gate['reply']})}\n\n"
            yield f"event: sentence\ndata: {json.dumps({'event': 'sentence', 'text': direct_gate['reply']})}\n\n"
            yield f"event: done\ndata: {json.dumps(direct_gate)}\n\n"

        return StreamingResponse(_gate_gen(), media_type="text/event-stream", headers={"Cache-Control": "no-cache"})
    ship_dict = runtime.simulator.ship.model_dump()
    fleet_list = [a.model_dump() for a in runtime.simulator.allies.values()]
    actions = runtime.executor.list_triggerable_actions()
    timers_str = runtime.timers.prompt_summary(runtime.store.list_refinery_jobs(include_completed=False))

    compiled = runtime.compiler.compile(
        user_utterance=req.message,
        telemetry_snapshot=ship_dict,
        fleet_snapshot=fleet_list,
        available_actions=actions,
        recent_history=runtime.recent_history,
        pilot_callsign=runtime.config.pilot_callsign,
        ship_name=runtime.config.ship_name,
        persona=runtime.config.persona,
        clock_info=runtime.config.current_clock_info(),
        timers_summary=timers_str,
        gamelog_info=runtime.gamelog.status_dict(),
    )

    async def event_gen():
        started = time.perf_counter()

        async def _broadcast_ui(cmd: dict[str, Any]) -> None:
            if "cmd_id" not in cmd:
                cmd["cmd_id"] = f"cmd_{int(time.time() * 1000)}_{id(cmd) % 10000}"
            await runtime.broadcast({"type": "ui_command", "command": cmd})

        async for evt in runtime.llm.respond_stream(
            compiled=compiled,
            recent_history=runtime.recent_history,
            telemetry_snapshot=ship_dict,
            fleet_snapshot=fleet_list,
            on_ui_command=_broadcast_ui,
        ):
            ev_name = evt["event"]
            if ev_name == "done":
                result = evt["result"]
                _finalize_chat_turn(compiled, result)
                if result.get("mood"):
                    runtime.current_mood = str(result["mood"]).upper()
                    await runtime.broadcast({"type": "mood_update", "mood": runtime.current_mood})
                payload = {
                    **result,
                    "elapsed_ms": round((time.perf_counter() - started) * 1000),
                    "injection_flagged": compiled.injection_flagged,
                    "injection_reasons": compiled.injection_reasons,
                    "retrieved_memories": [
                        {
                            "id": m.id,
                            "domain": m.domain,
                            "truth_class": m.truth_class,
                            "provenance": m.provenance,
                            "content": m.content,
                            "bm25_rank": m.bm25_rank,
                            "vector_score": m.vector_score,
                            "rrf_score": m.rrf_score,
                        }
                        for m in compiled.retrieved_memories
                    ],
                    "retrieved_history_count": len(compiled.retrieved_history),
                    "pending_confirmations": runtime.executor.list_pending(),
                }
                yield f"event: done\ndata: {json.dumps(payload)}\n\n"
            elif ev_name == "ui_command":
                cmd = evt["command"]
                if "cmd_id" not in cmd:
                    cmd["cmd_id"] = f"cmd_{int(time.time() * 1000)}_{id(cmd) % 10000}"
                yield f"event: ui_command\ndata: {json.dumps(cmd)}\n\n"
            else:
                yield f"event: {ev_name}\ndata: {json.dumps(evt)}\n\n"

    return StreamingResponse(
        event_gen(),
        media_type="text/event-stream",
        headers={"Cache-Control": "no-cache", "X-Accel-Buffering": "no"},
    )


@app.get("/api/docs/reference")
def get_api_reference_doc() -> dict[str, Any]:
    if not API_DOC_PATH.is_file():
        return {"path": str(API_DOC_PATH), "markdown": "", "sections": [], "indexed_chunks": 0}
    md = API_DOC_PATH.read_text(encoding="utf-8")
    sections = parse_markdown_api_sections(md)
    canon_count = len(runtime.store.list_memories(limit=100, domain="api_canon"))
    return {
        "path": "docs/STAR_CITIZEN_AND_AETHER_API.md",
        "markdown": md,
        "sections": sections,
        "indexed_chunks": canon_count,
    }


@app.get("/api/memories")
def list_memories(q: str | None = None, domain: str | None = None) -> dict[str, Any]:
    if q:
        hits = runtime.store.hybrid_search(q, top_k=10)
        return {
            "mode": "hybrid_rrf",
            "query": q,
            "items": [
                {
                    "id": m.id,
                    "semantic_key": m.semantic_key,
                    "domain": m.domain,
                    "truth_class": m.truth_class,
                    "provenance": m.provenance,
                    "scope": m.scope,
                    "content": m.content,
                    "bm25_rank": m.bm25_rank,
                    "vector_score": m.vector_score,
                    "rrf_score": m.rrf_score,
                }
                for m in hits
            ],
        }
    return {
        "mode": "list",
        "items": runtime.store.list_memories(limit=60, domain=domain),
        "security_audit": runtime.store.list_security_audit(limit=15),
    }


@app.post("/api/memories")
def create_memory(req: MemoryCreateRequest) -> dict[str, Any]:
    return runtime.store.add_memory(
        content=req.content,
        domain=req.domain,
        truth_class=req.truth_class,
        provenance="pilot_manual_entry",
        scope=req.scope,
    )


@app.get("/api/actions")
def list_actions() -> dict[str, Any]:
    return {
        "actions": runtime.executor.list_triggerable_actions(),
        "receipts": runtime.store.list_receipts(limit=30),
        "pending_confirmations": runtime.executor.list_pending(),
    }


@app.post("/api/actions/execute")
def execute_action(req: ActionRequest) -> dict[str, Any]:
    return runtime.executor.execute(
        action_id=req.action_id,
        source="ui_command",
        confirmed=req.confirmed,
    )


@app.post("/api/actions/confirm")
async def confirm_action(req: ConfirmRequest) -> dict[str, Any]:
    rcpt = runtime.executor.confirm_pending(req.token, approve=req.approve)
    if str(rcpt.get("action_id", "")).startswith("switch_model:") and rcpt.get("status") == "CONFIRMED":
        await runtime.broadcast(
            {"type": "ui_command", "command": {"type": "config_updated", "cmd_id": f"cmd_{int(time.time() * 1000)}"}}
        )
    return rcpt


@app.post("/api/scenario")
def trigger_scenario(req: ScenarioRequest) -> dict[str, Any]:
    detail = runtime.simulator.trigger_scenario(req.scenario)
    return {"scenario": req.scenario, "detail": detail}


@app.get("/api/clock")
def get_clock() -> dict[str, Any]:
    return {
        "clock": runtime.config.current_clock_info(),
        "recent_incidents": runtime.store.list_recent_friend_incidents(limit=10),
    }


@app.post("/api/clock")
async def update_clock(req: ClockUpdateRequest) -> dict[str, Any]:
    rcpt, cmds = runtime.llm._execute_set_clock(req.model_dump(), provider_label="ui_clock")
    runtime._clock_cache = runtime.config.current_clock_info()
    runtime._clock_cache_at = time.time()
    for cmd in cmds:
        await runtime.broadcast({"type": "ui_command", "command": cmd})
    return {"receipt": rcpt, "clock": runtime._clock_cache}


@app.get("/api/codex")
def query_codex(q: str | None = None, limit: int = 8) -> dict[str, Any]:
    return {
        "locked": True,
        "count": runtime.store.codex.count(),
        "items": runtime.store.codex.search(q, top_k=limit) if q else runtime.store.codex.list_all(limit=limit),
    }


@app.post("/api/followup/test")
async def trigger_test_followup() -> dict[str, Any]:
    """Simulate a 62-minute-old buddy crisis ('Steve') and trigger AETHER's autonomous time-aware check-in!"""
    inc = runtime.store.record_friend_incident(
        friend_name="Steve",
        ship_name="Aegis Sabre",
        incident_type="ALLY_CRITICAL",
        zone="Yela Asteroid Belt",
        summary="Steve's hull dropped to critical over at Yela Asteroid Belt.",
        occurred_at=time.time() - 3720.0,
    )
    evt = await runtime.emit_friend_followup(inc)
    return {"incident": inc, "event": evt}


@app.websocket("/ws/telemetry")
async def ws_telemetry(ws: WebSocket) -> None:
    await ws.accept()
    runtime.ui_clients.add(ws)
    try:
        while True:
            await ws.receive_text()
    except WebSocketDisconnect:
        runtime.ui_clients.discard(ws)


@app.websocket("/ws/fleet")
async def ws_fleet_relay(ws: WebSocket) -> None:
    """Inbound WebSocket endpoint for allied Fleet Relay clients (relay/aether_relay.py)."""
    await ws.accept()
    try:
        while True:
            raw = await ws.receive_text()
            payload = json.loads(raw)
            ally = runtime.simulator.upsert_relay_ally(payload)
            await ws.send_text(json.dumps({"ack": True, "callsign": ally.callsign}))
    except WebSocketDisconnect:
        pass


@app.get("/api/lobby/status")
def lobby_status(reveal: bool = False) -> dict[str, Any]:
    return runtime.lobby_client.status_dict(reveal_code=reveal)


@app.post("/api/persona/sliders")
async def update_persona_sliders(req: PersonaSlidersRequest) -> dict[str, Any]:
    rcpt, cmds = runtime.llm._execute_set_personality_sliders(req.model_dump(exclude_none=True), provider_label="ui_sliders")
    for cmd in cmds:
        await runtime.broadcast({"type": "ui_command", "command": cmd})
    return {"persona": runtime.config.persona.model_dump(), "receipt": rcpt}


@app.get("/api/timers")
def get_timers() -> dict[str, Any]:
    return {
        "quantanium": runtime.timers.status_dict(),
        "refinery_jobs": runtime.store.list_refinery_jobs(include_completed=True),
    }


@app.post("/api/timers")
async def manage_timers_endpoint(req: TimerManageRequest) -> dict[str, Any]:
    rcpt, cmds = runtime.llm._execute_manage_timers(req.model_dump(), provider_label="ui_timers")
    for cmd in cmds:
        await runtime.broadcast({"type": "ui_command", "command": cmd})
    return {
        "receipt": rcpt,
        "quantanium": runtime.timers.status_dict(),
        "refinery_jobs": runtime.store.list_refinery_jobs(include_completed=True),
    }


@app.get("/api/trade/routes")
async def get_trade_routes(cargo_scu: int = 96, budget_auec: int = 500_000, q: str = "") -> dict[str, Any]:
    return await runtime.uex.recommend_routes(cargo_scu=cargo_scu, budget_auec=budget_auec, commodity_filter=q)


@app.get("/api/gamelog/status")
def get_gamelog_status() -> dict[str, Any]:
    return runtime.gamelog.status_dict()


@app.get("/api/keybinds/profile")
def get_keybind_profile_endpoint() -> dict[str, Any]:
    return runtime.keybind_profile.status_dict(ptt_key=runtime.config.global_ptt_key)


@app.get("/api/tactical/route")
async def get_tactical_quantum_route(
    origin: str = "",
    destination: str = "Bloom",
    drive_size: str = "S2",
    plot_on_holo: bool = False,
) -> dict[str, Any]:
    orig = origin.strip() or runtime.simulator.ship.planet or "Crusader"
    plan = plan_quantum_route(
        origin=orig,
        destination=destination,
        drive_size=drive_size,
        quantum_fuel_pct=runtime.simulator.ship.quantum_fuel_pct,
    )
    if plot_on_holo:
        cmd = {
            "type": "hologram_command",
            "action": "plot_route",
            "target": plan["holo_route"]["to_node"],
            "system": plan["holo_route"]["system"],
            "route": plan["holo_route"],
            "cmd_id": f"cmd_{int(time.time() * 1000)}_rt",
        }
        await runtime.broadcast({"type": "ui_command", "command": cmd})
    return plan


@app.post("/api/tactical/mining")
def post_tactical_mining_calc(req: MiningCalcRequest) -> dict[str, Any]:
    return analyze_mining_rock(
        ore_name=req.ore_name,
        mass=req.mass,
        resistance_pct=req.resistance_pct,
        instability=req.instability,
        composition_pct=req.composition_pct,
        ship_type=req.ship_type,
    )


@app.get("/api/tactical/combat")
def get_tactical_combat_advisor(enemy_ship: str = "Cutlass Black") -> dict[str, Any]:
    return analyze_combat_threat(
        enemy_ship=enemy_ship,
        own_ship=runtime.config.ship_name or "RSI Zeus Mk II",
    )


@app.get("/api/logbook")
def get_pilot_logbook_endpoint(limit: int = 25) -> dict[str, Any]:
    return runtime.store.get_pilot_logbook_summary(limit=limit)


@app.post("/api/logbook")
def add_pilot_logbook_endpoint(req: LogbookEntryRequest) -> dict[str, Any]:
    loc = req.location.strip() or runtime.simulator.ship.zone
    entry = runtime.store.add_pilot_log_entry(
        category=req.category,
        summary=req.summary,
        auec_delta=req.auec_delta,
        scu=req.scu,
        location=loc,
    )
    return {
        "entry": entry,
        "summary": runtime.store.get_pilot_logbook_summary(limit=25),
    }


@app.get("/api/kos")
def list_kos_endpoint() -> dict[str, Any]:
    return {
        "items": runtime.store.list_kos_dossier(limit=50),
        "aboard_crew": list(runtime.gamelog.aboard_crew),
    }


@app.post("/api/kos")
def upsert_kos_endpoint(req: KosUpsertRequest) -> dict[str, Any]:
    try:
        entry = runtime.store.upsert_kos_entry(
            handle=req.handle,
            reason=req.reason,
            threat_level=req.threat_level,
            last_ship=req.last_ship,
            last_zone=req.last_zone or runtime.simulator.ship.zone,
            added_by="pilot_ui",
        )
        if entry["threat_level"] != "FRIENDLY_ESCORT":
            runtime._stage_kos_for_squad(entry["handle"])
    except ValueError as exc:
        raise HTTPException(status_code=400, detail=str(exc)) from exc
    return {"entry": entry, "items": runtime.store.list_kos_dossier(limit=50)}


@app.post("/api/kos/remove")
def remove_kos_endpoint(req: KosRemoveRequest) -> dict[str, Any]:
    removed = runtime.store.remove_kos_entry(req.handle)
    return {"removed": removed, "items": runtime.store.list_kos_dossier(limit=50)}


@app.get("/api/fixer")
def get_fixer_endpoint() -> dict[str, Any]:
    return runtime.fixer.status_dict()


@app.post("/api/fixer")
async def manage_fixer_endpoint(req: FixerActionRequest) -> dict[str, Any]:
    fleet_list = [a.model_dump() for a in runtime.simulator.allies.values()]
    rcpt, spoken, cmds = runtime.llm._execute_generate_fixer_contract(
        {"action": req.action, "style": req.style},
        runtime.simulator.ship.model_dump(),
        fleet_list,
        "ui_fixer",
    )
    for cmd in cmds:
        await runtime.broadcast({"type": "ui_command", "command": {**cmd, "cmd_id": f"cmd_{int(time.time() * 1000)}_fx"}})
    return {"receipt": rcpt, "spoken": spoken, "fixer": runtime.fixer.status_dict()}


@app.post("/api/crew/split")
def post_crew_split_endpoint(req: CrewSplitRequest) -> dict[str, Any]:
    explicit = req.crew_handles
    if explicit is None:
        relayed = [
            a.callsign
            for a in runtime.simulator.allies.values()
            if a.relay_source not in ("", "simulated", "simulator")
        ]
        explicit = list(runtime.gamelog.aboard_crew) + relayed
    return calculate_crew_payout_split(
        gross_revenue_auec=req.gross_revenue_auec,
        upfront_cost_auec=req.upfront_cost_auec,
        crew_handles=explicit,
        captain_handle=runtime.config.pilot_callsign or runtime.config.persona.pilot_name,
        captain_hull_bonus_pct=req.captain_hull_bonus_pct,
    )


@app.get("/api/macros")
def list_macros_endpoint() -> dict[str, Any]:
    return {"macros": list(COCKPIT_VOICE_MACROS.values())}


@app.post("/api/macros/execute")
async def execute_macro_endpoint(req: MacroExecuteRequest) -> dict[str, Any]:
    res = execute_cockpit_macro(req.macro, runtime.executor, source="ui_macro")
    runtime.current_mood = str(res["mood"]).upper()
    await runtime.broadcast({"type": "mood_update", "mood": runtime.current_mood})
    return res


@app.post("/api/klescher/calc")
def post_klescher_calc_endpoint(req: KlescherCalcRequest) -> dict[str, Any]:
    return calculate_klescher_parole(
        sentence_hours=req.sentence_hours,
        sentence_minutes=req.sentence_minutes,
        current_merits=req.current_merits,
    )


@app.post("/api/timers/asop")
def post_asop_claim_endpoint(req: AsopClaimRequest) -> dict[str, Any]:
    if req.action == "clear":
        runtime.timers.clear_asop_claims()
        return {"asop_claims": []}
    claim = runtime.timers.start_asop_claim(
        ship_name=req.ship_name or runtime.config.ship_name or "RSI Galaxy",
        expedited=req.expedited,
    )
    return {"claim": claim, "asop_claims": runtime.timers.list_asop_claims()}


@app.post("/api/radio/next")
def post_radio_next_endpoint(req: RadioNextRequest) -> dict[str, Any]:
    return runtime.radio.next_segment(mode=req.mode, guess=req.guess)


@app.post("/api/lobby/create")
async def lobby_create(req: LobbyCreateRequest) -> dict[str, Any]:
    return await runtime.lobby_client.create_lobby(relay_url=req.relay_url)


@app.post("/api/lobby/join")
async def lobby_join(req: LobbyJoinRequest) -> dict[str, Any]:
    try:
        return await runtime.lobby_client.join_lobby(req.invite_code, relay_url=req.relay_url, role="member")
    except ValueError as exc:
        return {"active": False, "error": str(exc)}


@app.post("/api/lobby/leave")
async def lobby_leave() -> dict[str, Any]:
    return await runtime.lobby_client.leave_lobby()


@app.websocket("/ws/lobby/{room_token}")
async def ws_encrypted_lobby(ws: WebSocket, room_token: str) -> None:
    """Zero-knowledge encrypted lobby relay: forwards opaque AES-256-GCM blobs only; never sees keys or plaintext."""
    clean_token = "".join(ch for ch in room_token if ch.isalnum())[:32]
    if len(clean_token) < 16:
        await ws.close(code=1008)
        return
    await ws.accept()
    joined = await runtime.lobby_hub.join(clean_token, ws)
    if not joined:
        await ws.close(code=1013)
        return
    try:
        while True:
            raw_blob = await ws.receive_text()
            await runtime.lobby_hub.forward_opaque(clean_token, ws, raw_blob)
    except WebSocketDisconnect:
        runtime.lobby_hub.leave(clean_token, ws)
    except Exception:
        runtime.lobby_hub.leave(clean_token, ws)


# === DESKTOP LAUNCHER PRE-FLIGHT, CUSTOM INSTALLER, AI PING & STATIC SPA HOSTING ===


@app.get("/api/launcher/preflight")
async def launcher_preflight() -> dict[str, Any]:
    """Return complete installation, runtime, Star Citizen, AI provider & voice readiness snapshot for the Launcher."""
    spa_dir = resolve_resource_path("frontend_dist")
    desktop_lnk = get_desktop_shortcut_path()
    start_lnk = get_start_menu_shortcut_path()
    game_link = await asyncio.to_thread(runtime.grpc_bridge.refresh_game_link)
    p2_status = await runtime.voice.probe_player2()
    install_info = await asyncio.to_thread(get_install_status)
    return {
        "version": "0.4.0",
        "is_frozen_exe": is_frozen_exe(),
        "exe_path": str(Path(sys.executable).resolve()) if is_frozen_exe() else str(resolve_resource_path("dist/AETHER.exe")),
        "data_dir": str(DATA_DIR),
        "db_path": runtime.config.db_path,
        "show_launcher_on_startup": bool(runtime.config.show_launcher_on_startup),
        "desktop_shortcut_exists": desktop_lnk.is_file(),
        "desktop_shortcut_path": str(desktop_lnk),
        "start_menu_shortcut_exists": start_lnk.is_file(),
        "spa_dist_ready": (spa_dir / "index.html").is_file(),
        "api_doc_ready": API_DOC_PATH.is_file(),
        "codex_count": runtime.store.codex.count(),
        "install": install_info,
        "star_citizen": {
            "game_link": game_link,
            "gamelog": runtime.gamelog.status_dict(),
            "keybinds": runtime.keybind_profile.status_dict(ptt_key=runtime.config.global_ptt_key),
        },
        "ai_provider": {
            "active": runtime.config.llm_provider,
            "player2_base_url": runtime.config.player2_base_url,
            "player2_model": runtime.config.player2_model,
            "player2_online": bool(p2_status.get("api_online")),
            "player2_joules": p2_status.get("joules"),
            "player2_version": p2_status.get("client_version"),
            "openrouter_key_set": bool(runtime.config.openrouter_api_key),
            "openrouter_model": runtime.config.openrouter_model,
        },
        "voice": {
            "tts_provider": runtime.config.tts_provider,
            "tts_enabled": runtime.config.tts_enabled,
            "elevenlabs_voice_id": runtime.config.elevenlabs_voice_id,
            "elevenlabs_key_set": bool(runtime.config.elevenlabs_api_key),
        },
    }


@app.post("/api/launcher/browse-folder")
async def launcher_browse_folder(req: LauncherBrowseFolderRequest) -> dict[str, Any]:
    """Open native Windows Folder Browser dialog so the user can pick their exact install directory."""
    return await asyncio.to_thread(pick_folder_windows, req.initial_dir)


@app.post("/api/launcher/validate-install-dir")
async def launcher_validate_install_dir(req: LauncherInstallRequest) -> dict[str, Any]:
    """Validate a candidate installation directory (blocks OS roots/system dirs & checks write permission)."""
    ok, resolved, detail = await asyncio.to_thread(validate_install_dir, req.target_dir, True)
    return {
        "ok": ok,
        "resolved_dir": str(resolved) if resolved else "",
        "detail": detail,
    }


@app.post("/api/launcher/install")
async def launcher_install_to_folder(req: LauncherInstallRequest) -> dict[str, Any]:
    """Install AETHER.exe to the user's chosen directory with optional portable data vault, shortcuts & HKCU registration."""
    result = await asyncio.to_thread(
        install_aether_to_directory,
        target_dir=req.target_dir,
        portable_data_in_install_dir=req.portable_data_in_install_dir,
        create_desktop_shortcut=req.create_desktop_shortcut,
        create_start_menu_shortcut=req.create_start_menu_shortcut,
        register_windows_app=req.register_windows_app,
    )
    if not result.get("ok"):
        raise HTTPException(status_code=400, detail=result.get("detail") or "Installation failed.")
    return result


@app.post("/api/launcher/open-folder")
async def launcher_open_folder(req: LauncherOpenFolderRequest) -> dict[str, Any]:
    """Open an existing local installation or data folder in Windows Explorer."""
    ok, detail = await asyncio.to_thread(open_folder_in_explorer, req.path)
    if not ok:
        raise HTTPException(status_code=400, detail=detail)
    return {"ok": True, "detail": detail}


@app.post("/api/launcher/ping-llm")
async def launcher_ping_llm(req: LauncherPingRequest) -> dict[str, Any]:
    """Perform a live round-trip AI Provider Ping with real millisecond latency & actionable setup diagnostics."""
    if not runtime.rate_limiter.allow("launcher_ping"):
        raise HTTPException(status_code=429, detail="AI provider ping rate limit exceeded (45/min).")

    provider = (req.provider or runtime.config.llm_provider or "player2").strip().lower()
    if provider not in {"player2", "openrouter", "demo"}:
        raise HTTPException(status_code=400, detail=f"Unsupported AI provider '{provider}'.")

    if provider == "demo":
        return {
            "ok": True,
            "provider": "demo",
            "model": "Built-in Offline Demo Co-Pilot",
            "latency_ms": 0,
            "status_code": 200,
            "reply_preview": "ONLINE — Deterministic Offline Co-Pilot Ready",
            "detail": "Offline Demo mode active. Zero API keys required; all Star Citizen Game.log, Codex, timers, combat/mining math & HOSAS macros work locally.",
        }

    started = time.perf_counter()

    if provider == "player2":
        base = runtime.config.player2_base_url.rstrip("/")
        model = (req.model if req.model is not None else runtime.config.player2_model).strip()
        try:
            async with httpx.AsyncClient(timeout=14.0) as client:
                h_resp = await client.get(
                    f"{base}/v1/health",
                    headers={"player2-game-key": runtime.config.player2_game_key},
                )
                if h_resp.status_code != 200:
                    elapsed = round((time.perf_counter() - started) * 1000)
                    return {
                        "ok": False,
                        "provider": "player2",
                        "model": model or "Player2 Default",
                        "latency_ms": elapsed,
                        "status_code": h_resp.status_code,
                        "reply_preview": "",
                        "detail": f"Player2 health endpoint returned HTTP {h_resp.status_code}. Make sure the Player2 Desktop App is open and signed in.",
                    }
                h_json = h_resp.json() if h_resp.headers.get("content-type", "").startswith("application/json") else {}
                headers = {
                    "Content-Type": "application/json",
                    "player2-game-key": runtime.config.player2_game_key,
                    "player2-resource": "launcher-preflight-ping",
                }
                if model:
                    headers["player2-suggested-model"] = model
                chat_resp = await client.post(
                    f"{base}/v1/chat/completions",
                    headers=headers,
                    json={
                        "messages": [
                            {"role": "system", "content": "Reply with exactly two words: LINK ONLINE."},
                            {"role": "user", "content": "Pre-flight handshake."},
                        ],
                        "max_tokens": 16,
                        "temperature": 0.0,
                    },
                )
                elapsed = round((time.perf_counter() - started) * 1000)
                if chat_resp.status_code == 200:
                    body = chat_resp.json()
                    choices = body.get("choices") or []
                    msg_content = str((choices[0].get("message") or {}).get("content") or "ONLINE").strip() if choices else "ONLINE"
                    actual_model = str(body.get("model") or model or "Player2 Default")
                    joules = h_json.get("joules")
                    ver = h_json.get("client_version")
                    extra = f" | v{ver}" if ver else ""
                    if joules is not None:
                        extra += f" | {joules} Joules"
                    return {
                        "ok": True,
                        "provider": "player2",
                        "model": actual_model,
                        "latency_ms": elapsed,
                        "status_code": 200,
                        "reply_preview": msg_content[:80],
                        "joules": joules,
                        "client_version": ver,
                        "detail": f"Player2 LLM responded in {elapsed} ms ({actual_model}{extra}). Ready for flight!",
                    }
                if chat_resp.status_code == 402:
                    return {
                        "ok": False,
                        "provider": "player2",
                        "model": model or "Player2 Default",
                        "latency_ms": elapsed,
                        "status_code": 402,
                        "reply_preview": "",
                        "detail": "Player2 returned HTTP 402 (insufficient Joules/credits). Top up Player2 or switch to OpenRouter / Offline Demo.",
                    }
                return {
                    "ok": False,
                    "provider": "player2",
                    "model": model or "Player2 Default",
                    "latency_ms": elapsed,
                    "status_code": chat_resp.status_code,
                    "reply_preview": "",
                    "detail": f"Player2 chat probe failed (HTTP {chat_resp.status_code}). Check that you are signed into the Player2 desktop app.",
                }
        except Exception as exc:
            elapsed = round((time.perf_counter() - started) * 1000)
            return {
                "ok": False,
                "provider": "player2",
                "model": model or "Player2 Default",
                "latency_ms": elapsed,
                "status_code": 0,
                "reply_preview": "",
                "detail": f"Could not reach Player2 at {base} ({exc.__class__.__name__}). Start the Player2 Desktop App, or switch to OpenRouter / Offline Demo.",
            }

    # provider == "openrouter"
    key = (req.api_key_override or runtime.config.openrouter_api_key or "").strip()
    model = (req.model or runtime.config.openrouter_model or "anthropic/claude-3.7-sonnet").strip()
    if not key:
        return {
            "ok": False,
            "provider": "openrouter",
            "model": model,
            "latency_ms": 0,
            "status_code": 401,
            "reply_preview": "",
            "detail": "No OpenRouter API key is saved yet. Paste an sk-or-v1-... key or click '1-Click OpenRouter OAuth' first.",
        }

    try:
        async with httpx.AsyncClient(timeout=16.0) as client:
            key_resp = await client.get(
                "https://openrouter.ai/api/v1/auth/key",
                headers={"Authorization": f"Bearer {key}"},
            )
            if key_resp.status_code != 200:
                elapsed = round((time.perf_counter() - started) * 1000)
                return {
                    "ok": False,
                    "provider": "openrouter",
                    "model": model,
                    "latency_ms": elapsed,
                    "status_code": key_resp.status_code,
                    "reply_preview": "",
                    "detail": f"OpenRouter rejected your API key (HTTP {key_resp.status_code}). Re-authenticate or check your key.",
                }
            kdata = key_resp.json().get("data") or {}
            chat_resp = await client.post(
                "https://openrouter.ai/api/v1/chat/completions",
                headers={
                    "Content-Type": "application/json",
                    "Authorization": f"Bearer {key}",
                    "HTTP-Referer": "https://github.com/KennyG1990/aether-sc-companion",
                    "X-Title": "AETHER Star Citizen AI Companion",
                },
                json={
                    "model": model,
                    "messages": [
                        {"role": "system", "content": "Reply with exactly two words: LINK ONLINE."},
                        {"role": "user", "content": "Pre-flight handshake."},
                    ],
                    "max_tokens": 16,
                    "temperature": 0.0,
                },
            )
            elapsed = round((time.perf_counter() - started) * 1000)
            if chat_resp.status_code == 200:
                body = chat_resp.json()
                choices = body.get("choices") or []
                msg_content = str((choices[0].get("message") or {}).get("content") or "ONLINE").strip() if choices else "ONLINE"
                actual_model = str(body.get("model") or model)
                label = str(kdata.get("label") or "OpenRouter Key")
                return {
                    "ok": True,
                    "provider": "openrouter",
                    "model": actual_model,
                    "latency_ms": elapsed,
                    "status_code": 200,
                    "reply_preview": msg_content[:80],
                    "detail": f"OpenRouter ({label}) responded via {actual_model} in {elapsed} ms. Ready for flight!",
                }
            err_msg = ""
            try:
                err_msg = str((chat_resp.json().get("error") or {}).get("message") or "")
            except Exception:
                pass
            suffix = f": {err_msg[:140]}" if err_msg else ""
            return {
                "ok": False,
                "provider": "openrouter",
                "model": model,
                "latency_ms": elapsed,
                "status_code": chat_resp.status_code,
                "reply_preview": "",
                "detail": f"OpenRouter completion failed (HTTP {chat_resp.status_code}){suffix}. Check model ID or account credits.",
            }
    except Exception as exc:
        elapsed = round((time.perf_counter() - started) * 1000)
        return {
            "ok": False,
            "provider": "openrouter",
            "model": model,
            "latency_ms": elapsed,
            "status_code": 0,
            "reply_preview": "",
            "detail": f"OpenRouter network error ({exc.__class__.__name__}). Verify internet connectivity.",
        }


@app.post("/api/launcher/install-shortcut")
async def launcher_install_shortcut() -> dict[str, Any]:
    """Create Desktop and Start Menu shortcuts pointing to AETHER.exe (no admin rights required)."""
    desktop_lnk = get_desktop_shortcut_path()
    start_lnk = get_start_menu_shortcut_path()

    if is_frozen_exe():
        exe_file = Path(sys.executable).resolve()
        target_exe = str(exe_file)
        target_args = ""
        work_dir = str(exe_file.parent)
        icon_loc = f"{target_exe},0"
    else:
        packaged_exe = resolve_resource_path("dist/AETHER.exe")
        ico_file = resolve_resource_path("packaging/aether.ico")
        if packaged_exe.is_file():
            target_exe = str(packaged_exe)
            target_args = ""
            work_dir = str(packaged_exe.parent)
            icon_loc = f"{target_exe},0"
        else:
            launcher_ps1 = resolve_resource_path("start-aether.ps1")
            target_exe = "powershell.exe"
            target_args = f'-ExecutionPolicy Bypass -File "{launcher_ps1}"'
            work_dir = str(launcher_ps1.parent)
            icon_loc = str(ico_file) if ico_file.is_file() else ""

    ok_desk, desk_res = await asyncio.to_thread(
        create_windows_lnk, desktop_lnk, target_exe, target_args, work_dir, icon_loc
    )
    ok_start, start_res = await asyncio.to_thread(
        create_windows_lnk, start_lnk, target_exe, target_args, work_dir, icon_loc
    )
    return {
        "ok": ok_desk,
        "desktop_shortcut_path": str(desktop_lnk),
        "start_menu_shortcut_created": ok_start,
        "target": target_exe,
        "detail": (
            f"Shortcuts created on Desktop & Start Menu -> {target_exe}"
            if (ok_desk and ok_start)
            else (f"Desktop shortcut created -> {target_exe}" if ok_desk else f"Failed to create shortcut: {desk_res}")
        ),
    }


@app.post("/api/launcher/enable-grpc-env")
async def launcher_enable_grpc_env() -> dict[str, Any]:
    """Set user-level GRPC_CLIENT_SERVER_ENABLED=true in HKCU\\Environment for Star Citizen 4.10+ live telemetry."""
    if sys.platform != "win32":
        return {"ok": False, "grpc_env_enabled": False, "detail": "Windows Registry env helper requires Windows."}
    try:
        import winreg  # type: ignore

        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, r"Environment", 0, winreg.KEY_SET_VALUE) as key:
            winreg.SetValueEx(key, "GRPC_CLIENT_SERVER_ENABLED", 0, winreg.REG_SZ, "true")
        os.environ["GRPC_CLIENT_SERVER_ENABLED"] = "true"
        try:
            # Broadcast WM_SETTINGCHANGE so newly launched RSI Launcher inherits the env var immediately
            HWND_BROADCAST = 0xFFFF
            WM_SETTINGCHANGE = 0x001A
            ctypes.windll.user32.SendMessageTimeoutW(
                HWND_BROADCAST, WM_SETTINGCHANGE, 0, "Environment", 0x0002, 1000, None
            )
        except Exception:
            pass
        game_link = await asyncio.to_thread(runtime.grpc_bridge.refresh_game_link)
        await runtime.broadcast({"type": "game_link_update", "game_link": game_link})
        return {
            "ok": True,
            "grpc_env_enabled": bool(game_link.get("grpc_env_enabled")),
            "game_link": game_link,
            "detail": "Set GRPC_CLIENT_SERVER_ENABLED=true in your Windows user environment. Restart the RSI Launcher & Star Citizen to activate gRPC on 127.0.0.1:2942.",
        }
    except Exception as exc:
        return {
            "ok": False,
            "grpc_env_enabled": False,
            "detail": f"Could not write HKCU\\Environment ({exc.__class__.__name__}: {exc}).",
        }


_SPA_DIST_DIR = resolve_resource_path("frontend_dist")
_SPA_INDEX_HTML = _SPA_DIST_DIR / "index.html"
_SPA_ASSETS_DIR = _SPA_DIST_DIR / "assets"

if _SPA_ASSETS_DIR.is_dir():
    app.mount("/assets", StaticFiles(directory=str(_SPA_ASSETS_DIR)), name="aether_spa_assets")


@app.get("/", include_in_schema=False)
def serve_spa_root():
    if _SPA_INDEX_HTML.is_file():
        return FileResponse(str(_SPA_INDEX_HTML))
    return HTMLResponse(
        "<html><body style='background:#010507;color:#5eead4;font-family:Segoe UI,sans-serif;padding:40px;'>"
        "<h2>AETHER Backend Online</h2>"
        "<p>Compiled frontend bundle not found at <code>frontend/dist</code>. "
        "Run <code>npm run build</code> inside <code>frontend/</code> or open <code>http://localhost:5173</code> in dev mode.</p>"
        "</body></html>",
        status_code=200,
    )


@app.get("/{full_path:path}", include_in_schema=False)
def serve_spa_fallback(full_path: str):
    clean = (full_path or "").lstrip("/")
    if clean == "api" or clean.startswith("api/") or clean == "ws" or clean.startswith("ws/"):
        raise HTTPException(status_code=404, detail="API endpoint not found.")
    if _SPA_DIST_DIR.is_dir():
        try:
            root_resolved = _SPA_DIST_DIR.resolve()
            candidate = (_SPA_DIST_DIR / clean).resolve()
            candidate.relative_to(root_resolved)
            if candidate.is_file():
                return FileResponse(str(candidate))
        except ValueError:
            raise HTTPException(status_code=403, detail="Forbidden path.")
    if _SPA_INDEX_HTML.is_file():
        return FileResponse(str(_SPA_INDEX_HTML))
    raise HTTPException(status_code=404, detail="Not found.")
