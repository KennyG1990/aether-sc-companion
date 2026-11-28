"""Deterministic Star Citizen Timers & Parole Math:
  1. Volatile Quantanium 15-Minute Cargo Countdown (`QuantaniumTimerManager`)
  2. ASOP Ship Insurance Claim Countdown (Stock vs Expedited across Star Citizen hulls)
  3. Klescher Rehabilitation Facility (Aberdeen) Merit, Gem & O2 Kiosk Parole Calculator
"""

from __future__ import annotations

import math
import time
from typing import Any
import uuid


# Star Citizen 4.x ASOP Insurance Claim Profiles: (aliases, canonical_name, stock_min, expedited_min, expedite_auec)
ASOP_SHIP_CLAIM_SPECS: tuple[tuple[tuple[str, ...], str, float, float, int], ...] = (
    (("arrow", "gladius", "pisces", "c8r", "fury", "buccaneer", "100i"), "Light Fighter / Snub", 4.0, 1.0, 1_850),
    (("f7a", "hornet", "sabre", "avenger", "titan", "300i", "325a", "syulen"), "Medium Fighter", 6.5, 1.6, 3_200),
    (("cutlass", "prospector", "vulture", "freelancer", "c1", "spirit", "f8c"), "Cutlass / Industrial S2", 8.0, 2.0, 4_600),
    (("zeus", "vanguard", "ares", "ion", "inferno", "eclipse", "mercury", "msr"), "Zeus Mk II / Heavy S3", 10.5, 2.6, 6_900),
    (("corsair", "constellation", "connie", "andromeda", "taurus", "mole", "redeemer", "retaliator"), "Constellation / Corsair / MOLE", 14.5, 3.6, 11_400),
    (("c2", "m2", "hercules", "caterpillar", "starfarer", "600i"), "C2 Hercules / Heavy Freighter", 19.0, 4.8, 16_800),
    (("galaxy", "perseus", "carrack", "reclaimer", "hammerhead"), "RSI Galaxy / Perseus / Sub-Capital", 26.0, 6.5, 26_500),
    (("polaris", "890", "idris", "hull c"), "Aegis Polaris / Capital Hull", 38.0, 9.5, 44_000),
)


def lookup_asop_claim_spec(ship_query: str) -> dict[str, Any]:
    q = (ship_query or "RSI Zeus Mk II").strip().lower()
    for aliases, group_label, stock_m, exp_m, exp_fee in ASOP_SHIP_CLAIM_SPECS:
        if any(a in q for a in aliases):
            return {
                "ship_name": ship_query.strip() or group_label,
                "class_label": group_label,
                "stock_minutes": stock_m,
                "expedited_minutes": exp_m,
                "expedite_fee_auec": exp_fee,
            }
    return {
        "ship_name": ship_query.strip() or "Star Citizen Vessel",
        "class_label": "Medium Multi-Crew",
        "stock_minutes": 10.5,
        "expedited_minutes": 2.6,
        "expedite_fee_auec": 6_900,
    }


def calculate_klescher_parole(
    sentence_hours: float = 0.0,
    sentence_minutes: float = 45.0,
    current_merits: int = 0,
) -> dict[str, Any]:
    """Calculate Klescher Aberdeen prison escape options (`1 Merit = 1 Second` sentence reduction)."""
    total_seconds = max(0, int(round(float(sentence_hours) * 3600.0 + float(sentence_minutes) * 60.0)))
    have_merits = max(0, int(current_merits))
    merits_needed = max(0, total_seconds - have_merits)

    # Klescher mineral & contract values in SC 4.x
    hadanite_gems = int(math.ceil(merits_needed / 620.0)) if merits_needed else 0
    hadanite_nodes = int(math.ceil(hadanite_gems / 11.0)) if hadanite_gems else 0
    aphorite_gems = int(math.ceil(merits_needed / 290.0)) if merits_needed else 0
    dolivine_gems = int(math.ceil(merits_needed / 150.0)) if merits_needed else 0
    o2_kiosk_missions = int(math.ceil(merits_needed / 10_000.0)) if merits_needed else 0

    best_strategy = (
        "Take a Depth 8-12 O2 Kiosk Maintenance contract — clears multi-hour CrimeStat sentences in ~7 minutes!"
        if merits_needed >= 6_500
        else f"Mine {hadanite_gems} Hadanite gems (~{max(1, hadanite_nodes)} rock nodes in Depth 3-5) and deposit at the commissary chute."
    )
    hrs, rem = divmod(merits_needed, 3600)
    mins = rem // 60
    time_label = f"{hrs}h {mins:02d}m" if hrs else f"{mins}m"

    return {
        "sentence_seconds": total_seconds,
        "current_merits": have_merits,
        "merits_needed": merits_needed,
        "remaining_sentence_label": time_label,
        "hadanite_gems": hadanite_gems,
        "hadanite_nodes_est": hadanite_nodes,
        "aphorite_gems": aphorite_gems,
        "dolivine_gems": dolivine_gems,
        "o2_kiosk_missions": o2_kiosk_missions,
        "recommended_strategy": best_strategy,
    }


class QuantaniumTimerManager:
    """Tracks volatile Quantanium cargo decay (900s default) AND ASOP ship insurance claim timers."""

    THRESHOLDS: tuple[tuple[int, str, str], ...] = (
        (600, "INFO", "Ten minutes remaining on volatile Quantanium cargo — set course for the nearest Lagrange refinery."),
        (300, "CAUTION", "Five minutes left on Quantanium stability! Get landing clearance at the refinery pad soon."),
        (120, "CRITICAL", "Two minutes to Quantanium critical instability! Land and store your ship immediately!"),
        (60, "CRITICAL", "Sixty seconds until Quantanium cargo detonation! Store the ship at ASOP or jettison cargo NOW!"),
        (0, "CRITICAL", "Quantanium containment lost — cargo detonation imminent!"),
    )

    def __init__(self) -> None:
        self.active: bool = False
        self.started_at: float = 0.0
        self.expires_at: float = 0.0
        self.scu: float = 32.0
        self._fired_thresholds: set[int] = set()
        # Active ASOP ship claim timers: claim_id -> dict
        self.asop_claims: dict[str, dict[str, Any]] = {}

    def start(self, duration_sec: float = 900.0, scu: float = 32.0) -> dict[str, Any]:
        now = time.time()
        self.active = True
        self.started_at = now
        self.expires_at = now + max(10.0, float(duration_sec))
        self.scu = float(scu)
        self._fired_thresholds.clear()
        return self.status_dict()

    def stop(self) -> dict[str, Any]:
        self.active = False
        self.started_at = 0.0
        self.expires_at = 0.0
        self._fired_thresholds.clear()
        return self.status_dict()

    def start_asop_claim(
        self,
        ship_name: str,
        expedited: bool = False,
        override_minutes: float | None = None,
    ) -> dict[str, Any]:
        spec = lookup_asop_claim_spec(ship_name)
        mins = (
            max(0.0, float(override_minutes))
            if override_minutes is not None
            else (spec["expedited_minutes"] if expedited else spec["stock_minutes"])
        )
        now = time.time()
        cid = f"asop_{uuid.uuid4().hex[:6]}"
        claim = {
            "id": cid,
            "ship_name": spec["ship_name"],
            "expedited": bool(expedited),
            "expedite_fee_auec": spec["expedite_fee_auec"] if expedited else 0,
            "duration_sec": round(mins * 60.0, 1),
            "started_at": now,
            "ready_at": now + mins * 60.0,
            "notified": False,
        }
        self.asop_claims[cid] = claim
        return self.list_asop_claims()[-1]

    def clear_asop_claims(self) -> None:
        self.asop_claims.clear()

    def list_asop_claims(self) -> list[dict[str, Any]]:
        now = time.time()
        out: list[dict[str, Any]] = []
        for c in self.asop_claims.values():
            rem = max(0.0, float(c["ready_at"]) - now)
            mm, ss = divmod(int(rem), 60)
            out.append(
                {
                    **c,
                    "remaining_sec": round(rem, 1),
                    "formatted": "READY" if rem <= 0 else f"{mm:02d}:{ss:02d}",
                    "ready": rem <= 0,
                }
            )
        return out

    def status_dict(self) -> dict[str, Any]:
        if not self.active:
            return {"active": False, "remaining_sec": 0.0, "formatted": "INACTIVE", "scu": 0.0}
        rem = max(0.0, self.expires_at - time.time())
        mm, ss = divmod(int(rem), 60)
        return {
            "active": True,
            "remaining_sec": round(rem, 1),
            "formatted": f"{mm:02d}:{ss:02d}",
            "scu": self.scu,
            "expires_at": self.expires_at,
        }

    def poll_alerts(self) -> list[dict[str, Any]]:
        alerts: list[dict[str, Any]] = []
        now = time.time()

        if self.active:
            rem = self.expires_at - now
            for sec_mark, sev, msg in self.THRESHOLDS:
                if rem <= sec_mark and sec_mark not in self._fired_thresholds:
                    self._fired_thresholds.add(sec_mark)
                    alerts.append(
                        {
                            "event_id": f"qtm_{uuid.uuid4().hex[:8]}",
                            "event_type": "QUANTANIUM_TIMER",
                            "severity": sev,
                            "summary": msg,
                            "timestamp": now,
                        }
                    )
            if rem <= 0:
                self.active = False

        for c in list(self.asop_claims.values()):
            if not c["notified"] and now >= float(c["ready_at"]):
                c["notified"] = True
                alerts.append(
                    {
                        "event_id": f"asop_{c['id']}",
                        "event_type": "ASOP_CLAIM_READY",
                        "severity": "INFO",
                        "summary": f"ASOP Terminal Update: your {c['ship_name']} insurance claim is complete and ready for hangar retrieval!",
                        "timestamp": now,
                    }
                )

        return alerts

    def prompt_summary(self, refinery_jobs: list[dict[str, Any]]) -> str:
        parts: list[str] = []
        st = self.status_dict()
        if st["active"]:
            parts.append(f"VOLATILE QUANTANIUM TIMER ACTIVE: {st['formatted']} remaining ({st['scu']:.0f} SCU)")
        active_claims = [c for c in self.list_asop_claims() if not c["ready"]]
        if active_claims:
            c_strs = [f"{c['ship_name']} ({c['formatted']})" for c in active_claims[:3]]
            parts.append("ASOP Claims: " + ", ".join(c_strs))
        open_jobs = [j for j in refinery_jobs if not j.get("notified")]
        if open_jobs:
            j_strs: list[str] = []
            for j in open_jobs[:4]:
                eta_txt = "READY" if j["ready"] else f"{int(j['remaining_sec'] // 60)}m left"
                j_strs.append(f"{j['scu']:.0f} SCU {j['ore_name']} at {j['station']} ({eta_txt})")
            parts.append("Refinery Jobs: " + "; ".join(j_strs))
        return " | ".join(parts)
