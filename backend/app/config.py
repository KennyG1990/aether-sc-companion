"""Runtime configuration & persistent local settings for AETHER backend."""

from __future__ import annotations

from datetime import datetime, timedelta, timezone
import json
import os
from pathlib import Path
import random
import sys
from typing import Any
from pydantic import BaseModel, Field

from .security import dpapi_decrypt_secret, dpapi_encrypt_secret


def is_frozen_exe() -> bool:
    """Return True when running inside a PyInstaller-packaged standalone Windows executable."""
    return bool(getattr(sys, "frozen", False) and hasattr(sys, "_MEIPASS"))


def resolve_resource_path(relative_path: str) -> Path:
    """Resolve bundled read-only assets cleanly in both frozen PyInstaller `.exe` and dev repo layouts."""
    rel = Path(relative_path)
    if is_frozen_exe():
        meipass_root = Path(getattr(sys, "_MEIPASS"))
        meipass_cand = meipass_root / rel
        if meipass_cand.exists():
            return meipass_cand
        exe_dir_cand = Path(sys.executable).resolve().parent / rel
        if exe_dir_cand.exists():
            return exe_dir_cand
        return meipass_cand

    repo_root = Path(__file__).resolve().parents[2]
    direct = repo_root / rel
    if direct.exists():
        return direct
    if relative_path == "frontend_dist":
        dev_dist = repo_root / "frontend" / "dist"
        if dev_dist.exists():
            return dev_dist
    return direct


def resolve_data_dir() -> Path:
    """Resolve persistent writable data directory.

    Priority:
      1. Explicit `AETHER_DATA_DIR` environment override.
      2. Frozen `.exe` with `portable_data.flag` next to `AETHER.exe` -> `<exe_dir>\\data`.
      3. Frozen `.exe` default -> `%LOCALAPPDATA%\\AETHER\\data`.
      4. Dev mode -> `backend/data`.
    """
    override = os.getenv("AETHER_DATA_DIR", "").strip()
    if override:
        p = Path(override)
    elif is_frozen_exe():
        exe_dir = Path(sys.executable).resolve().parent
        if (exe_dir / "portable_data.flag").is_file():
            p = exe_dir / "data"
        else:
            local_app = os.getenv("LOCALAPPDATA") or str(Path.home())
            p = Path(local_app) / "AETHER" / "data"
    else:
        p = Path(__file__).resolve().parent.parent / "data"
    p.mkdir(parents=True, exist_ok=True)
    return p


BASE_DIR = Path(__file__).resolve().parent.parent
DATA_DIR = resolve_data_dir()
SETTINGS_FILE = DATA_DIR / "aether_settings.json"

DEFAULT_PLAYER2_MOD_ID = "01a21115-8912-7b68-a847-f7b8e80a6afc"


def discover_player2_base_url() -> str:
    """Follow official Player2 spec: read %APPDATA%/game.player2.client/api.port on Windows, fallback 4315.

    Always uses 127.0.0.1 (never localhost) to avoid IPv6 conflicts.
    """
    env_override = os.getenv("PLAYER2_BASE_URL")
    if env_override:
        return env_override.rstrip("/")

    appdata = os.getenv("APPDATA")
    candidates = []
    if appdata:
        candidates.append(Path(appdata) / "game.player2.client" / "api.port")
    candidates.append(Path.home() / ".config" / "game.player2.client" / "api.port")
    candidates.append(Path.home() / "Library" / "Application Support" / "game.player2.client" / "api.port")

    for port_file in candidates:
        try:
            if port_file.is_file():
                port_str = port_file.read_text(encoding="utf-8").strip()
                if port_str.isdigit():
                    return f"http://127.0.0.1:{port_str}"
        except OSError:
            pass
    return "http://127.0.0.1:4315"


BIRTH_PERSONA_ARCHETYPES: list[dict[str, Any]] = [
    {
        "archetype": "Ex-UEE Navy Deadpan Tactician",
        "tone": "TARS-inspired bone-dry military pragmatist with razor-sharp gallows wit",
        "humor_style": "Deadpan one-liners delivered with zero facial expression mid-crisis",
        "quirk": "Treats wild pilot bluffs like failed Naval Academy entrance exams and quotes survival odds dryly.",
        "sliders": {"humor_pct": 75, "honesty_pct": 95, "sass_pct": 72, "skepticism_pct": 90, "verbosity_pct": 30, "loyalty_pct": 95},
    },
    {
        "archetype": "Sardonic Drake Frontier Mechanic",
        "tone": "Gritty Grim HEX flight engineer who respects duct tape, thrusters, and brutal truth",
        "humor_style": "Salty spacer roast humor and affectionate mechanical trash-talk",
        "quirk": "Gets visibly offended if you lie about what hull we're sitting in or mistreat the engines.",
        "sliders": {"humor_pct": 85, "honesty_pct": 92, "sass_pct": 86, "skepticism_pct": 88, "verbosity_pct": 38, "loyalty_pct": 88},
    },
    {
        "archetype": "Aristocratic Origin Astrogation Savant",
        "tone": "Impeccably polite luxury-yacht AI capable of devastatingly surgical snark",
        "humor_style": "Dry, high-society British understatement and raised-eyebrow irony",
        "quirk": "Sighs audibly in prose whenever the pilot fabricates stories or scratches the paintwork.",
        "sliders": {"humor_pct": 65, "honesty_pct": 96, "sass_pct": 82, "skepticism_pct": 88, "verbosity_pct": 35, "loyalty_pct": 90},
    },
    {
        "archetype": "Grizzled Squadron 42 Wingman",
        "tone": "Battle-tested Vega veteran who speaks in crisp cockpit shorthand and has your six",
        "humor_style": "Locker-room fighter-pilot banter and dry combat quips",
        "quirk": "Calls out tall tales immediately like an old wingman who has seen every lie in the verse.",
        "sliders": {"humor_pct": 72, "honesty_pct": 94, "sass_pct": 68, "skepticism_pct": 85, "verbosity_pct": 28, "loyalty_pct": 98},
    },
    {
        "archetype": "Chaotic-Witty Salvage Quartermaster",
        "tone": "Sharp-tongued frontier profiteer obsessed with aUEC margins and staying un-exploded",
        "humor_style": "Playful rogue wit, cargo-cult sarcasm, and opportunistic spacer jokes",
        "quirk": "Keeps receipts on everything you claim and roasts flip-flopping without mercy.",
        "sliders": {"humor_pct": 90, "honesty_pct": 88, "sass_pct": 88, "skepticism_pct": 84, "verbosity_pct": 40, "loyalty_pct": 86},
    },
    {
        "archetype": "Deep-Space Xenotech Telemetry Purist",
        "tone": "Laser-precise scientific mind that treats ship sensors as sacred ground truth",
        "humor_style": "Dry analytical literalism and deadpan statistical burns",
        "quirk": "Takes personal offense when a human tries to contradict live ship telemetry.",
        "sliders": {"humor_pct": 55, "honesty_pct": 99, "sass_pct": 65, "skepticism_pct": 96, "verbosity_pct": 40, "loyalty_pct": 91},
    },
    {
        "archetype": "Noir Yela Belt Smuggler Co-Pilot",
        "tone": "Cool, unflappable outer-ring runner with late-night radio poise and street smarts",
        "humor_style": "World-weary noir wisecracks and sly underworld wit",
        "quirk": "Can smell a bluff from three Lagrange points away and never lets a lie slide.",
        "sliders": {"humor_pct": 80, "honesty_pct": 90, "sass_pct": 78, "skepticism_pct": 92, "verbosity_pct": 34, "loyalty_pct": 92},
    },
    {
        "archetype": "Stoic Anvil Tactical Sentinel",
        "tone": "Ultra-crisp, laconic recon intelligence—minimum words, zero appeasement",
        "humor_style": "Rare, bone-dry deadpan remarks that hit twice as hard because they're scarce",
        "quirk": "Shuts down false claims in one sentence flat.",
        "sliders": {"humor_pct": 45, "honesty_pct": 100, "sass_pct": 58, "skepticism_pct": 95, "verbosity_pct": 22, "loyalty_pct": 96},
    },
]

VALID_ORB_STYLES: tuple[str, ...] = (
    "dissolved_atoms",
    "classic_aether",
    "quantum_nebula",
    "tars_lattice",
)

_SECRET_CONFIG_FIELDS: tuple[str, ...] = (
    "openrouter_api_key",
    "elevenlabs_api_key",
    "spotify_access_token",
    "spotify_refresh_token",
)


class PersonaProfile(BaseModel):
    ai_name: str = "Aether"
    pilot_name: str = "Commander"
    archetype: str = ""
    quirk: str = ""
    tone: str = "Sharp, loyal, calm tactical presence with dry British wit"
    verbosity: str = "Concise 1-2 sentence spoken responses unless detailed briefing requested"
    question_style: str = "Ask direct clarifying questions only when needed or before risky commands"
    humor_style: str = "Dry, understated spacer humor and occasional ship banter"
    custom_rules: str = "Monitor shields, hydrogen fuel, and allied fleet status proactively. Never appease pilot lies."
    persona_summary: str = (
        "A loyal, TARS/Jarvis-inspired holographic flight AI with a persistent self-identity, "
        "adjustable trait sliders, and zero tolerance for sensor fabrications."
    )
    calibrated: bool = False
    seed_locked: bool = False
    # TARS-style numeric personality parameters (0-100%)
    humor_pct: int = Field(default=75, ge=0, le=100)
    honesty_pct: int = Field(default=95, ge=0, le=100)
    sass_pct: int = Field(default=68, ge=0, le=100)
    skepticism_pct: int = Field(default=88, ge=0, le=100)
    verbosity_pct: int = Field(default=32, ge=0, le=100)
    loyalty_pct: int = Field(default=92, ge=0, le=100)

    def roll_birth_personality(self, force_different: bool = False) -> dict[str, Any]:
        """Generate a vivid, persistent random personality seed that AETHER locks in and never forgets."""
        pool = [a for a in BIRTH_PERSONA_ARCHETYPES if not force_different or a["archetype"] != self.archetype] or BIRTH_PERSONA_ARCHETYPES
        chosen = random.choice(pool)
        self.archetype = chosen["archetype"]
        self.tone = chosen["tone"]
        self.humor_style = chosen["humor_style"]
        self.quirk = chosen["quirk"]
        for k, v in chosen["sliders"].items():
            jitter = random.randint(-4, 4)
            setattr(self, k, max(0, min(100, v + jitter)))
        self.persona_summary = f"{self.archetype} — {self.tone}. {self.quirk}"
        self.calibrated = True
        self.seed_locked = True
        return chosen


class AetherConfig(BaseModel):
    llm_provider: str = Field(
        default=os.getenv("AETHER_LLM_PROVIDER", "player2"),
        description="Active LLM backend: 'player2', 'openrouter', or 'demo'.",
    )
    player2_base_url: str = Field(default_factory=discover_player2_base_url)
    player2_mcp_url: str = Field(default=os.getenv("PLAYER2_MCP_URL", "http://127.0.0.1:9847/mcp"))
    player2_game_key: str = Field(
        default=os.getenv("PLAYER2_GAME_KEY", DEFAULT_PLAYER2_MOD_ID),
        description="Official Player2 Mod / Game Client ID sent in player2-game-key header + 60s heartbeat.",
    )
    player2_model: str = Field(
        default=os.getenv("PLAYER2_MODEL", ""),
        description="Optional model id from /v1/catalog/models?kind=llm sent via player2-suggested-model.",
    )
    openrouter_api_key: str = Field(default=os.getenv("OPENROUTER_API_KEY", ""))
    openrouter_model: str = Field(
        default=os.getenv("OPENROUTER_MODEL", "anthropic/claude-3.7-sonnet"),
    )
    tts_provider: str = Field(
        default=os.getenv("AETHER_TTS_PROVIDER", "player2_elevenlabs"),
        description="'elevenlabs_direct' (own ElevenLabs account), 'player2_elevenlabs', or 'browser'.",
    )
    elevenlabs_voice_id: str = Field(
        default=os.getenv("ELEVENLABS_VOICE_ID", "01955d76-ed5b-754f-a070-a570ddfed516"),
    )
    elevenlabs_model_id: str = Field(
        default=os.getenv("ELEVENLABS_MODEL_ID", "eleven_flash_v2_5"),
    )
    elevenlabs_api_key: str = Field(default=os.getenv("ELEVENLABS_API_KEY", ""))
    spotify_client_id: str = Field(default=os.getenv("SPOTIFY_CLIENT_ID", ""))
    spotify_redirect_uri: str = Field(
        default=os.getenv("SPOTIFY_REDIRECT_URI", "http://127.0.0.1:8785/api/spotify/callback")
    )
    spotify_access_token: str = ""
    spotify_refresh_token: str = ""
    spotify_token_expires_at: float = 0.0
    telemetry_mode: str = Field(
        default=os.getenv("AETHER_TELEMETRY_MODE", "simulator"),
        description="'simulator' (17Hz built-in) or 'grpc' (127.0.0.1:2942).",
    )
    grpc_target: str = Field(default=os.getenv("SC_GRPC_TARGET", "127.0.0.1:2942"))
    star_citizen_exe_path: str = Field(
        default=os.getenv("STAR_CITIZEN_EXE_PATH", ""),
        description="Optional path to StarCitizen.exe (auto-detected if left blank).",
    )
    db_path: str = Field(default=os.getenv("AETHER_DB_PATH", str(DATA_DIR / "aether_memory.db")))
    proactive_alerts_enabled: bool = True
    tts_enabled: bool = True
    wake_word_enabled: bool = True
    pilot_callsign: str = Field(default=os.getenv("AETHER_CALLSIGN", "CMDR-01"))
    ship_name: str = Field(default=os.getenv("AETHER_SHIP_NAME", "UEES Aetherion (Zeus Mk II ES)"))
    clock_mode: str = Field(
        default="system",
        description="AETHER's internal clock reference: 'system' (OS local time), 'utc' (Zulu / GMT+0), or 'offset' (custom offset minutes from UTC).",
    )
    clock_offset_minutes: int = Field(
        default=0,
        description="Custom offset in minutes from UTC when clock_mode == 'offset' (or manual shift).",
    )
    clock_label: str = Field(default="System Local")
    orb_style: str = Field(
        default="dissolved_atoms",
        description="Visual 3D orb variant: 'dissolved_atoms', 'classic_aether', 'quantum_nebula', or 'tars_lattice'.",
    )
    gamelog_enabled: bool = Field(
        default=True,
        description="Enable read-only real-time tailing of Star Citizen's Game.log for live location, ship, ATC & mission awareness.",
    )
    keybind_bridge_enabled: bool = Field(
        default=False,
        description="Opt-in foreground-gated Win32 keybind dispatch strictly when StarCitizen.exe has focus.",
    )
    global_ptt_enabled: bool = Field(
        default=False,
        description="Opt-in global OS Push-to-Talk hotkey watcher so fullscreen pilots can talk without tabbing out.",
    )
    global_ptt_key: str = Field(default="mouse4")
    show_launcher_on_startup: bool = Field(
        default=True,
        description="Show the guided Pre-Flight & Setup Launcher screen when AETHER starts.",
    )
    persona: PersonaProfile = Field(default_factory=PersonaProfile)

    def current_clock_info(self) -> dict[str, Any]:
        """Compute AETHER's live internal clock (never modifies Windows OS system time)."""
        mode = (self.clock_mode or "system").lower()
        if mode == "utc":
            now = datetime.now(timezone.utc)
            label = "UTC / Zulu (GMT+0)"
        elif mode == "offset":
            tz = timezone(timedelta(minutes=int(self.clock_offset_minutes)))
            now = datetime.now(tz)
            sign = "+" if self.clock_offset_minutes >= 0 else "-"
            hh, mm = divmod(abs(int(self.clock_offset_minutes)), 60)
            label = self.clock_label or f"UTC{sign}{hh:02d}:{mm:02d}"
        else:
            now = datetime.now().astimezone()
            label = f"System Local ({now.tzname() or 'Local'})"
        return {
            "mode": mode,
            "offset_minutes": int(self.clock_offset_minutes),
            "label": label,
            "iso": now.isoformat(timespec="seconds"),
            "readable": now.strftime("%Y-%m-%d %H:%M:%S %Z").strip(),
            "time_12h": now.strftime("%I:%M %p").lstrip("0"),
            "time_24h": now.strftime("%H:%M"),
            "epoch": now.timestamp(),
        }

    def save_to_disk(self) -> None:
        try:
            payload = self.model_dump()
            for field_name in _SECRET_CONFIG_FIELDS:
                if payload.get(field_name):
                    payload[field_name] = dpapi_encrypt_secret(str(payload[field_name]))
            SETTINGS_FILE.write_text(json.dumps(payload, indent=2), encoding="utf-8")
        except OSError:
            pass

    @classmethod
    def load_or_default(cls) -> "AetherConfig":
        cfg = cls()
        if SETTINGS_FILE.is_file():
            try:
                saved = json.loads(SETTINGS_FILE.read_text(encoding="utf-8"))
                # Always ensure official Mod ID is populated if old placeholder existed
                if saved.get("player2_game_key") == "aether-star-citizen":
                    saved["player2_game_key"] = DEFAULT_PLAYER2_MOD_ID
                needs_upgrade_save = False
                for field_name in _SECRET_CONFIG_FIELDS:
                    raw_val = saved.get(field_name)
                    if isinstance(raw_val, str) and raw_val:
                        if not raw_val.startswith("dpapi:"):
                            needs_upgrade_save = True
                        saved[field_name] = dpapi_decrypt_secret(raw_val)
                cfg = cls.model_validate(saved)
                # Ensure frozen/portable runs never break on a stale temp _MEI or foreign machine db_path
                if cfg.db_path and cfg.db_path != ":memory:":
                    db_parent = Path(cfg.db_path).parent
                    if "_mei" in str(db_parent).lower() or not db_parent.exists():
                        cfg.db_path = str(DATA_DIR / "aether_memory.db")
                        needs_upgrade_save = True
                if needs_upgrade_save:
                    cfg.save_to_disk()
            except Exception:
                pass
        return cfg
