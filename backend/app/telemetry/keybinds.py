"""Opt-In Foreground-Gated Win32 Keybind Dispatcher, `actionmaps.xml` Importer & Global PTT Watcher.

Safety Invariants:
  1. 100% Easy Anti-Cheat (EAC) Safe: Reads `actionmaps.xml` read-only on disk and NEVER opens or reads
     `StarCitizen.exe` memory (`OpenProcess` / `ReadProcessMemory` are strictly forbidden).
  2. `dispatch_keybind_to_starcitizen()` ONLY sends hardware scan codes / XButtons when `GetForegroundWindow()`
     belongs to `StarCitizen.exe` PID — so it can NEVER accidentally type into Discord, browsers, or editors!
  3. Respects real dual-HOSAS `actionmaps.xml` semantics:
     - Custom `<rebind input="kb1_pgup"/>` or `<rebind input="kb1_mouse4"/>` overrides default keys automatically.
     - Explicit `<rebind input="kb1_ "/>` (trailing space) means the pilot UNBOUND keyboard for that action in SC
       (e.g. HOSAS-only on `js1_button12`) — AETHER never lies by sending a dead default keyboard key!
"""

from __future__ import annotations

import ctypes
from ctypes import wintypes
from pathlib import Path
import re
import sys
import time
from typing import Any
import xml.etree.ElementTree as ET

from .grpc_bridge import _find_windows_process_pid, discover_star_citizen_exe


_INPUT_MOUSE = 0
_INPUT_KEYBOARD = 1
_KEYEVENTF_EXTENDEDKEY = 0x0001
_KEYEVENTF_KEYUP = 0x0002
_KEYEVENTF_SCANCODE = 0x0008

_MOUSEEVENTF_XDOWN = 0x0080
_MOUSEEVENTF_XUP = 0x0100
_XBUTTON1 = 0x0001  # Mouse4
_XBUTTON2 = 0x0002  # Mouse5

# CryEngine / StarEngine `kb1_<token>` -> (Win32 DirectInput ScanCode, is_extended_key)
_CRY_SCANCODE_MAP: dict[str, tuple[int, bool]] = {
    "escape": (0x01, False),
    "1": (0x02, False),
    "2": (0x03, False),
    "3": (0x04, False),
    "4": (0x05, False),
    "5": (0x06, False),
    "6": (0x07, False),
    "7": (0x08, False),
    "8": (0x09, False),
    "9": (0x0A, False),
    "0": (0x0B, False),
    "minus": (0x0C, False),
    "equals": (0x0D, False),
    "backspace": (0x0E, False),
    "tab": (0x0F, False),
    "q": (0x10, False),
    "w": (0x11, False),
    "e": (0x12, False),
    "r": (0x13, False),
    "t": (0x14, False),
    "y": (0x15, False),
    "u": (0x16, False),
    "i": (0x17, False),
    "o": (0x18, False),
    "p": (0x19, False),
    "lbracket": (0x1A, False),
    "rbracket": (0x1B, False),
    "return": (0x1C, False),
    "enter": (0x1C, False),
    "lctrl": (0x1D, False),
    "rctrl": (0x1D, True),
    "a": (0x1E, False),
    "s": (0x1F, False),
    "d": (0x20, False),
    "f": (0x21, False),
    "g": (0x22, False),
    "h": (0x23, False),
    "j": (0x24, False),
    "k": (0x25, False),
    "l": (0x26, False),
    "semicolon": (0x27, False),
    "apostrophe": (0x28, False),
    "grave": (0x29, False),
    "lshift": (0x2A, False),
    "backslash": (0x2B, False),
    "z": (0x2C, False),
    "x": (0x2D, False),
    "c": (0x2E, False),
    "v": (0x2F, False),
    "b": (0x30, False),
    "n": (0x31, False),
    "m": (0x32, False),
    "comma": (0x33, False),
    "period": (0x34, False),
    "slash": (0x35, False),
    "rshift": (0x36, False),
    "np_multiply": (0x37, False),
    "lalt": (0x38, False),
    "ralt": (0x38, True),
    "space": (0x39, False),
    "capslock": (0x3A, False),
    "f1": (0x3B, False),
    "f2": (0x3C, False),
    "f3": (0x3D, False),
    "f4": (0x3E, False),
    "f5": (0x3F, False),
    "f6": (0x40, False),
    "f7": (0x41, False),
    "f8": (0x42, False),
    "f9": (0x43, False),
    "f10": (0x44, False),
    "np_7": (0x47, False),
    "np_8": (0x48, False),
    "np_9": (0x49, False),
    "np_subtract": (0x4A, False),
    "np_4": (0x4B, False),
    "np_5": (0x4C, False),
    "np_6": (0x4D, False),
    "np_add": (0x4E, False),
    "np_1": (0x4F, False),
    "np_2": (0x50, False),
    "np_3": (0x51, False),
    "np_0": (0x52, False),
    "np_period": (0x53, False),
    "f11": (0x57, False),
    "f12": (0x58, False),
    "np_enter": (0x1C, True),
    "np_divide": (0x35, True),
    "home": (0x47, True),
    "up": (0x48, True),
    "pgup": (0x49, True),
    "left": (0x4B, True),
    "right": (0x4D, True),
    "end": (0x4F, True),
    "down": (0x50, True),
    "pgdn": (0x51, True),
    "insert": (0x52, True),
    "delete": (0x53, True),
}

_PTT_VK_MAP: dict[str, int] = {
    "mouse4": 0x05,  # VK_XBUTTON1
    "mouse5": 0x06,  # VK_XBUTTON2
    "ralt": 0xA5,    # VK_RMENU
    "f9": 0x78,      # VK_F9
}

# Star Citizen 4.x canonical spaceship action mappings + default keyboard tokens
# Tuple: (preferred_actionmaps, sc_action_names, default_cry_combo, human_label)
SC_ACTION_SPECS: dict[str, tuple[tuple[str, ...], tuple[str, ...], str, str]] = {
    "toggle_landing_gear": (
        ("spaceship_movement",),
        ("v_toggle_landing_system",),
        "n",
        "Landing Gear",
    ),
    "set_master_mode_scm": (
        ("spaceship_movement",),
        ("v_master_mode_set_scm", "v_master_mode_cycle"),
        "b",
        "Master Mode SCM",
    ),
    "set_master_mode_nav": (
        ("spaceship_movement",),
        ("v_master_mode_set_nav", "v_master_mode_cycle"),
        "b",
        "Master Mode NAV",
    ),
    "toggle_lights": (
        ("lights_controller",),
        ("v_lights",),
        "l",
        "Exterior Headlights",
    ),
    "toggle_vtol": (
        ("spaceship_movement",),
        ("v_transform_cycle",),
        "k",
        "VTOL Thrusters",
    ),
    "toggle_doors": (
        ("spaceship_general",),
        ("v_toggle_all_doors",),
        "lalt+o",
        "Exterior Doors / Ramp",
    ),
    "request_landing": (
        ("spaceship_general", "seat_general"),
        ("v_atc_request",),
        "lalt+n",
        "Hail ATC Landing",
    ),
    "spool_quantum": (
        ("spaceship_quantum", "seat_general"),
        ("v_toggle_qdrive_engagement", "v_toggle_quantum_mode"),
        "b",
        "Quantum Drive Spool",
    ),
    "toggle_cruise_control": (
        ("spaceship_movement",),
        ("v_ifcs_toggle_cruise_control",),
        "c",
        "IFCS Cruise Control",
    ),
    "power_focus_shields": (
        ("spaceship_power",),
        ("v_engineering_assignment_shields_max", "v_engineering_assignment_shields_increase"),
        "f5",
        "Power Focus: Shields",
    ),
    "power_focus_weapons": (
        ("spaceship_power",),
        ("v_engineering_assignment_weapons_max", "v_engineering_assignment_weapons_increase"),
        "f6",
        "Power Focus: Weapons",
    ),
    "power_focus_thrusters": (
        ("spaceship_power",),
        ("v_engineering_assignment_engine_max", "v_engineering_assignment_engine_increase"),
        "f7",
        "Power Focus: Thrusters",
    ),
    "power_reset_focus": (
        ("spaceship_power",),
        ("v_engineering_assignment_reset",),
        "f8",
        "Power Reset Balanced",
    ),
    "launch_decoy": (
        ("spaceship_defensive",),
        ("v_weapon_countermeasure_decoy_launch",),
        "h",
        "Launch Countermeasure Decoy",
    ),
    "launch_noise": (
        ("spaceship_defensive",),
        ("v_weapon_countermeasure_noise_launch",),
        "j",
        "Deploy Countermeasure Noise",
    ),
    "equalize_shields": (
        ("spaceship_shields", "spaceship_defensive"),
        ("v_shield_reset_level",),
        "np_5",
        "Equalize Shield Quadrants",
    ),
    "target_nearest_hostile": (
        ("spaceship_targeting_advanced", "spaceship_targeting"),
        ("v_target_cycle_hostile_reset", "v_target_cycle_hostile_fwd", "v_target_cycle_attacker_fwd"),
        "t",
        "Target Nearest Hostile",
    ),
    "cycle_gimbal_mode": (
        ("spaceship_weapons", "spaceship_targeting"),
        ("v_target_toggle_gimbal_mode", "v_weapon_gimbal_mode_cycle"),
        "g",
        "Cycle Weapon Gimbal Mode",
    ),
    "toggle_mining_mode": (
        ("seat_general", "spaceship_mining"),
        ("v_toggle_mining_mode",),
        "m",
        "Mining / Salvage Mode",
    ),
    "radar_ping": (
        ("spaceship_radar", "spaceship_scanning"),
        ("v_invoke_ping",),
        "tab",
        "Active 360 Radar Ping",
    ),
}


class _MOUSEINPUT(ctypes.Structure):
    _fields_ = [
        ("dx", wintypes.LONG),
        ("dy", wintypes.LONG),
        ("mouseData", wintypes.DWORD),
        ("dwFlags", wintypes.DWORD),
        ("time", wintypes.DWORD),
        ("dwExtraInfo", ctypes.c_ulonglong),
    ]


class _KEYBDINPUT(ctypes.Structure):
    _fields_ = [
        ("wVk", wintypes.WORD),
        ("wScan", wintypes.WORD),
        ("dwFlags", wintypes.DWORD),
        ("time", wintypes.DWORD),
        ("dwExtraInfo", ctypes.c_ulonglong),
    ]


class _INPUT_UNION(ctypes.Union):
    _fields_ = [
        ("mi", _MOUSEINPUT),
        ("ki", _KEYBDINPUT),
    ]


class _INPUT(ctypes.Structure):
    _fields_ = [
        ("type", wintypes.DWORD),
        ("u", _INPUT_UNION),
    ]


def is_starcitizen_foreground() -> tuple[bool, int | None]:
    """Verify `StarCitizen.exe` is running AND currently owns the active Windows foreground window."""
    if sys.platform != "win32":
        return False, None
    sc_pid = _find_windows_process_pid("StarCitizen.exe")
    if sc_pid is None:
        return False, None
    user32 = ctypes.windll.user32
    hwnd = user32.GetForegroundWindow()
    if not hwnd:
        return False, sc_pid
    fg_pid = wintypes.DWORD(0)
    user32.GetWindowThreadProcessId(hwnd, ctypes.byref(fg_pid))
    return int(fg_pid.value) == int(sc_pid), sc_pid


def _parse_cry_combo(combo: str) -> tuple[list[tuple[int, bool]], int | None] | None:
    """Convert a CryEngine keyboard/mouse token like `lalt+n`, `pgup`, or `mouse4` into Win32 input steps."""
    parts = [p.strip().lower() for p in (combo or "").split("+") if p.strip()]
    if not parts:
        return None
    keys: list[tuple[int, bool]] = []
    xbutton: int | None = None
    for part in parts:
        if part == "mouse4":
            xbutton = _XBUTTON1
        elif part == "mouse5":
            xbutton = _XBUTTON2
        elif part in _CRY_SCANCODE_MAP:
            keys.append(_CRY_SCANCODE_MAP[part])
        else:
            return None
    return keys, xbutton


def _pretty_combo_label(combo: str) -> str:
    pretty_tokens = {
        "lalt": "LAlt",
        "ralt": "RAlt",
        "lctrl": "LCtrl",
        "rctrl": "RCtrl",
        "lshift": "LShift",
        "rshift": "RShift",
        "pgup": "PageUp",
        "pgdn": "PageDown",
        "np_5": "Numpad 5",
        "mouse4": "Mouse4",
        "mouse5": "Mouse5",
        "tab": "Tab",
        "space": "Space",
        "home": "Home",
        "end": "End",
    }
    parts = [p.strip().lower() for p in (combo or "").split("+") if p.strip()]
    return "+".join(pretty_tokens.get(p, p.upper()) for p in parts)


def _tap_combo(keys: list[tuple[int, bool]], xbutton: int | None = None, hold_sec: float = 0.045) -> bool:
    if sys.platform != "win32":
        return False
    user32 = ctypes.windll.user32
    for sc, is_ext in keys:
        flags = _KEYEVENTF_SCANCODE | (_KEYEVENTF_EXTENDEDKEY if is_ext else 0)
        inp = _INPUT(type=_INPUT_KEYBOARD, u=_INPUT_UNION(ki=_KEYBDINPUT(0, sc, flags, 0, 0)))
        user32.SendInput(1, ctypes.byref(inp), ctypes.sizeof(_INPUT))
    if xbutton is not None:
        minp = _INPUT(type=_INPUT_MOUSE, u=_INPUT_UNION(mi=_MOUSEINPUT(0, 0, xbutton, _MOUSEEVENTF_XDOWN, 0, 0)))
        user32.SendInput(1, ctypes.byref(minp), ctypes.sizeof(_INPUT))
    time.sleep(hold_sec)
    if xbutton is not None:
        minp_up = _INPUT(type=_INPUT_MOUSE, u=_INPUT_UNION(mi=_MOUSEINPUT(0, 0, xbutton, _MOUSEEVENTF_XUP, 0, 0)))
        user32.SendInput(1, ctypes.byref(minp_up), ctypes.sizeof(_INPUT))
    for sc, is_ext in reversed(keys):
        flags = _KEYEVENTF_SCANCODE | _KEYEVENTF_KEYUP | (_KEYEVENTF_EXTENDEDKEY if is_ext else 0)
        inp = _INPUT(type=_INPUT_KEYBOARD, u=_INPUT_UNION(ki=_KEYBDINPUT(0, sc, flags, 0, 0)))
        user32.SendInput(1, ctypes.byref(inp), ctypes.sizeof(_INPUT))
    return True


def resolve_actionmaps_path(configured_exe_path: str = "") -> Path | None:
    """Locate Star Citizen's live `actionmaps.xml` profile on disk (read-only)."""
    found, exe_str = discover_star_citizen_exe(configured_exe_path)
    candidates: list[Path] = []
    rel = Path("user") / "client" / "0" / "Profiles" / "default" / "actionmaps.xml"
    if found and exe_str:
        exe_p = Path(exe_str)
        candidates.append(exe_p.parent.parent / rel)
        candidates.append(exe_p.parent / rel)
    for drive in ("G:", "C:", "D:", "E:", "F:"):
        candidates.append(Path(f"{drive}\\StarCitizen\\LIVE") / rel)
        candidates.append(Path(f"{drive}\\Roberts Space Industries\\StarCitizen\\LIVE") / rel)
        candidates.append(Path(f"{drive}\\Program Files\\Roberts Space Industries\\StarCitizen\\LIVE") / rel)
    for c in candidates:
        try:
            if c.is_file():
                return c
        except OSError:
            continue
    return None


class StarCitizenActionMapsProfile:
    """Read-only parser & resolver for Star Citizen's `actionmaps.xml` (keyboard, mouse & HOSAS sticks)."""

    def __init__(self, configured_exe_path: str = "") -> None:
        self.configured_exe_path = configured_exe_path
        self.xml_path: Path | None = None
        self.profile_name: str = "default"
        self.devices: list[str] = []
        # (actionmap_name, action_name) -> list of raw input strings (e.g. ['kb1_pgup', 'js1_button18'])
        self._action_rebinds: dict[tuple[str, str], list[str]] = {}
        self._last_mtime: float = 0.0
        self.reload()

    def reload(self, xml_override_path: Path | None = None) -> None:
        target = xml_override_path or resolve_actionmaps_path(self.configured_exe_path)
        self.xml_path = target
        if not target or not target.is_file():
            return
        try:
            st = target.stat()
            if st.st_size > 2_097_152:
                return
            self._last_mtime = st.st_mtime
            raw_xml = target.read_text(encoding="utf-8", errors="replace")
            self.load_xml_string(raw_xml)
        except OSError:
            pass

    def load_xml_string(self, raw_xml: str) -> None:
        """Parse `actionmaps.xml` content deterministically (used by both live runtime and unit tests)."""
        self.devices = []
        self._action_rebinds = {}
        try:
            root = ET.fromstring(raw_xml)
        except ET.ParseError:
            return

        prof = root.find("ActionProfiles")
        search_root = prof if prof is not None else root
        if prof is not None and prof.attrib.get("profileName"):
            self.profile_name = prof.attrib["profileName"]

        seen_devs: set[str] = set()
        for dev in search_root.findall("deviceoptions"):
            raw_name = dev.attrib.get("name", "")
            clean_name = re.sub(r"\s*\{[0-9A-Fa-f\-]+\}\s*$", "", raw_name).strip()
            if clean_name and clean_name not in seen_devs:
                seen_devs.add(clean_name)
                self.devices.append(clean_name)

        for amap in search_root.findall("actionmap"):
            amap_name = amap.attrib.get("name", "").strip()
            if not amap_name:
                continue
            for act in amap.findall("action"):
                act_name = act.attrib.get("name", "").strip()
                if not act_name:
                    continue
                inputs = [rb.attrib.get("input", "") for rb in act.findall("rebind") if "input" in rb.attrib]
                if inputs:
                    self._action_rebinds[(amap_name, act_name)] = inputs

    def maybe_reload_if_changed(self) -> None:
        if not self.xml_path:
            self.xml_path = resolve_actionmaps_path(self.configured_exe_path)
        if self.xml_path and self.xml_path.is_file():
            try:
                mt = self.xml_path.stat().st_mtime
                if mt != self._last_mtime:
                    self.reload(self.xml_path)
            except OSError:
                pass

    def resolve_binding(self, action_id: str) -> dict[str, Any]:
        """Resolve an AETHER `action_id` against custom `actionmaps.xml` rebinds + SC 4.x defaults."""
        spec = SC_ACTION_SPECS.get(action_id)
        if not spec:
            return {
                "action_id": action_id,
                "supported": False,
                "dispatchable": False,
                "source": "unmapped",
                "combo": "",
                "key_label": "Unmapped",
                "hosas_bindings": [],
                "sc_action": "",
            }

        amap_names, sc_actions, default_combo, human_label = spec
        kb_custom_combo: str | None = None
        kb_explicit_unbound = False
        hosas_binds: list[str] = []
        matched_sc_action = sc_actions[0]

        for amap in amap_names:
            for sc_act in sc_actions:
                raw_inputs = self._action_rebinds.get((amap, sc_act))
                if not raw_inputs:
                    continue
                matched_sc_action = f"{amap}.{sc_act}"
                for inp in raw_inputs:
                    if inp.startswith("kb1_"):
                        suffix = inp[4:].strip()
                        if not suffix:
                            kb_explicit_unbound = True
                        elif _parse_cry_combo(suffix) is not None and kb_custom_combo is None:
                            kb_custom_combo = suffix
                    elif inp.startswith(("js1_", "js2_", "js3_", "js4_")):
                        js_tail = inp.split("_", 1)[1].strip()
                        if js_tail and inp not in hosas_binds:
                            hosas_binds.append(inp)
                if kb_custom_combo:
                    break
            if kb_custom_combo:
                break

        if kb_custom_combo:
            return {
                "action_id": action_id,
                "label": human_label,
                "supported": True,
                "dispatchable": True,
                "source": "actionmaps_custom",
                "combo": kb_custom_combo,
                "key_label": f"{_pretty_combo_label(kb_custom_combo)} (Custom XML)",
                "hosas_bindings": hosas_binds,
                "sc_action": matched_sc_action,
            }

        if kb_explicit_unbound:
            hosas_str = ", ".join(hosas_binds) if hosas_binds else "Unbound"
            return {
                "action_id": action_id,
                "label": human_label,
                "supported": True,
                "dispatchable": False,
                "source": "hosas_only_kb_unbound",
                "combo": "",
                "key_label": f"KB Unbound ({hosas_str})",
                "hosas_bindings": hosas_binds,
                "sc_action": matched_sc_action,
            }

        return {
            "action_id": action_id,
            "label": human_label,
            "supported": True,
            "dispatchable": True,
            "source": "sc_default",
            "combo": default_combo,
            "key_label": f"{_pretty_combo_label(default_combo)} (SC Default)",
            "hosas_bindings": hosas_binds,
            "sc_action": matched_sc_action,
        }

    def detect_ptt_conflicts(self, ptt_key: str = "mouse4") -> list[str]:
        """Check if `global_ptt_key` collides with any active binding in the pilot's `actionmaps.xml`."""
        token = f"kb1_{(ptt_key or 'mouse4').strip().lower()}"
        conflicts: list[str] = []
        for (amap, act), inputs in self._action_rebinds.items():
            for inp in inputs:
                if inp.strip().lower() == token or inp.strip().lower().endswith(f"+{(ptt_key or '').lower()}"):
                    conflicts.append(f"{amap}.{act}")
        return sorted(set(conflicts))

    def status_dict(self, ptt_key: str = "mouse4") -> dict[str, Any]:
        self.maybe_reload_if_changed()
        bindings = [self.resolve_binding(aid) for aid in SC_ACTION_SPECS]
        custom_count = sum(1 for b in bindings if b["source"] == "actionmaps_custom")
        unbound_count = sum(1 for b in bindings if b["source"] == "hosas_only_kb_unbound")
        conflicts = self.detect_ptt_conflicts(ptt_key)
        return {
            "xml_found": bool(self.xml_path and self.xml_path.is_file()),
            "xml_path": str(self.xml_path) if self.xml_path else "",
            "profile_name": self.profile_name,
            "devices": self.devices,
            "custom_rebinds_count": custom_count,
            "kb_unbound_hosas_only_count": unbound_count,
            "ptt_key": ptt_key,
            "ptt_conflicts": conflicts,
            "bindings": bindings,
        }


_DEFAULT_PROFILE: StarCitizenActionMapsProfile | None = None


def get_actionmaps_profile(configured_exe_path: str = "") -> StarCitizenActionMapsProfile:
    global _DEFAULT_PROFILE
    if _DEFAULT_PROFILE is None:
        _DEFAULT_PROFILE = StarCitizenActionMapsProfile(configured_exe_path=configured_exe_path)
    elif configured_exe_path and configured_exe_path != _DEFAULT_PROFILE.configured_exe_path:
        _DEFAULT_PROFILE.configured_exe_path = configured_exe_path
        _DEFAULT_PROFILE.reload()
    else:
        _DEFAULT_PROFILE.maybe_reload_if_changed()
    return _DEFAULT_PROFILE


def dispatch_keybind_to_starcitizen(
    action_id: str,
    profile: StarCitizenActionMapsProfile | None = None,
) -> tuple[bool, str]:
    """Send hardware scan code / XButton strictly if `StarCitizen.exe` owns the foreground window."""
    prof = profile or get_actionmaps_profile()
    resolved = prof.resolve_binding(action_id)
    if not resolved.get("supported"):
        return False, f"No retail keybind mapped for '{action_id}'."
    if not resolved.get("dispatchable"):
        hosas = ", ".join(resolved.get("hosas_bindings") or []) or "no keyboard bind"
        return (
            False,
            f"Keyboard key is explicitly unbound in your Star Citizen actionmaps.xml ({hosas}).",
        )
    parsed = _parse_cry_combo(str(resolved["combo"]))
    if parsed is None:
        return False, f"Unsupported key combo '{resolved['combo']}' for '{action_id}'."

    fg_ok, sc_pid = is_starcitizen_foreground()
    if sc_pid is None:
        return False, f"StarCitizen.exe is not running (resolved {resolved['key_label']})."
    if not fg_ok:
        return (
            False,
            f"StarCitizen.exe is in background — suppressed {resolved['key_label']} until game window is focused.",
        )

    keys, xbtn = parsed
    ok = _tap_combo(keys, xbtn)
    return (
        (True, f"Sent {resolved['key_label']} to StarCitizen.exe (PID {sc_pid}).")
        if ok
        else (False, f"Failed sending {resolved['key_label']}.")
    )


def is_global_ptt_pressed(key_name: str = "mouse4") -> bool:
    """Check if the configured global OS Push-to-Talk button is currently held down."""
    if sys.platform != "win32":
        return False
    vk = _PTT_VK_MAP.get((key_name or "mouse4").lower(), 0x05)
    state = ctypes.windll.user32.GetAsyncKeyState(vk)
    return bool(state & 0x8000)
