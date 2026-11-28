"""Star Citizen Commodity & Cargo Trade Route Advisor (Live UEX Corp 2.0 API + Curated 4.x Fallback)."""

from __future__ import annotations

import time
from typing import Any

import httpx


# Reliable Star Citizen 4.x baseline legal & frontier cargo trade margins (used when UEX API is offline or for route pairing)
CURATED_SC_ROUTES: list[dict[str, Any]] = [
    {
        "commodity": "Gold",
        "buy_at": "SMO-18 / Shubin SCD-1 (MicroTech / Daymar)",
        "sell_at": "New Babbage TDD / Area18 TDD",
        "buy_auec_scu": 6350,
        "sell_auec_scu": 7980,
        "risk": "Medium (Outpost pad pirates)",
        "system": "Stanton",
    },
    {
        "commodity": "Beryl",
        "buy_at": "SMO-10 / Shubin Mining SAL-2 (MicroTech / Crusader)",
        "sell_at": "Orison TDD (Crusader)",
        "buy_auec_scu": 2250,
        "sell_auec_scu": 2890,
        "risk": "Low (Safe high-volume C2/Hull-C staple)",
        "system": "Stanton",
    },
    {
        "commodity": "Taranite",
        "buy_at": "Maker's Point / Rappel (Hurston)",
        "sell_at": "Lorville TDD / Area18 TDD",
        "buy_auec_scu": 8150,
        "sell_auec_scu": 10320,
        "risk": "Medium",
        "system": "Stanton",
    },
    {
        "commodity": "Bexalite",
        "buy_at": "ARC-L1 / Arial Bezdek",
        "sell_at": "Area18 TDD / Lorville TDD",
        "buy_auec_scu": 6900,
        "sell_auec_scu": 8680,
        "risk": "Low-Medium",
        "system": "Stanton",
    },
    {
        "commodity": "Laranite",
        "buy_at": "Wala ArcCorp 045 / Bezdek (Arial)",
        "sell_at": "Area18 TDD",
        "buy_auec_scu": 2740,
        "sell_auec_scu": 3480,
        "risk": "Low",
        "system": "Stanton",
    },
    {
        "commodity": "Recycled Material Composite (RMC)",
        "buy_at": "Pickers Field / Rappel (Hurston) or Salvaged",
        "sell_at": "Orison TDD / Area18 TDD",
        "buy_auec_scu": 10800,
        "sell_auec_scu": 13950,
        "risk": "High (Hot PvP outpost)",
        "system": "Stanton",
    },
    {
        "commodity": "Quantanium (Refined)",
        "buy_at": "Refined at CRU-L1 / ARC-L1 (Mined)",
        "sell_at": "Area18 TDD / Orison TDD",
        "buy_auec_scu": 0,
        "sell_auec_scu": 25800,
        "risk": "Low post-refining (High while raw!)",
        "system": "Stanton",
    },
    {
        "commodity": "Stileron",
        "buy_at": "Pyro Frontier Outposts / Mined",
        "sell_at": "Checkmate / Stanton TDD via Jump Gate",
        "buy_auec_scu": 24000,
        "sell_auec_scu": 33500,
        "risk": "Extreme (Lawless Pyro)",
        "system": "Pyro",
    },
]


class UexTradeAdvisor:
    """Calculates best Star Citizen trade runs for a pilot's SCU capacity & aUEC budget, enriched by live UEX API."""

    def __init__(self) -> None:
        self._live_prices: dict[str, dict[str, float]] = {}
        self._cached_at: float = 0.0

    async def _refresh_live_uex(self) -> bool:
        if self._live_prices and (time.time() - self._cached_at < 600.0):
            return True
        try:
            async with httpx.AsyncClient(timeout=4.5) as client:
                r = await client.get("https://api.uexcorp.space/2.0/commodities")
                if r.status_code == 200:
                    body = r.json()
                    for item in body.get("data") or []:
                        name = str(item.get("name") or "").strip().lower()
                        buy_p = float(item.get("price_buy") or 0)
                        sell_p = float(item.get("price_sell") or 0)
                        if name and sell_p > 0:
                            self._live_prices[name] = {"buy": buy_p, "sell": sell_p}
                    if self._live_prices:
                        self._cached_at = time.time()
                        return True
        except Exception:
            pass
        return False

    async def recommend_routes(
        self,
        cargo_scu: int = 96,
        budget_auec: int = 500_000,
        commodity_filter: str = "",
        include_high_risk: bool = True,
    ) -> dict[str, Any]:
        live_ok = await self._refresh_live_uex()
        scu_cap = max(1, min(4608, int(cargo_scu or 96)))
        budget = max(10_000, int(budget_auec or 500_000))
        q_low = (commodity_filter or "").strip().lower()

        ranked: list[dict[str, Any]] = []
        for route in CURATED_SC_ROUTES:
            if not include_high_risk and ("High" in route["risk"] or "Extreme" in route["risk"]):
                continue
            cname = route["commodity"]
            if q_low and q_low not in cname.lower() and q_low not in route["buy_at"].lower() and q_low not in route["sell_at"].lower():
                continue

            buy_p = float(route["buy_auec_scu"])
            sell_p = float(route["sell_auec_scu"])
            live_entry = self._live_prices.get(cname.lower().split(" (")[0])
            if live_entry and live_entry["sell"] > live_entry["buy"] > 0 and buy_p > 0:
                buy_p = live_entry["buy"]
                sell_p = live_entry["sell"]

            if buy_p <= 0:
                # Mined/refined commodity
                load_scu = scu_cap
                cost = 0
                gross = int(round(load_scu * sell_p))
                profit = gross
            else:
                affordable_scu = int(budget // buy_p)
                load_scu = max(0, min(scu_cap, affordable_scu))
                if load_scu == 0:
                    continue
                cost = int(round(load_scu * buy_p))
                gross = int(round(load_scu * sell_p))
                profit = gross - cost

            ranked.append(
                {
                    "commodity": cname,
                    "buy_at": route["buy_at"],
                    "sell_at": route["sell_at"],
                    "scu_loaded": load_scu,
                    "investment_auec": cost,
                    "estimated_profit_auec": profit,
                    "profit_per_scu": int(round(sell_p - buy_p)),
                    "risk": route["risk"],
                    "source": "uex_live+curated" if live_ok else "curated_sc_4x",
                }
            )

        ranked.sort(key=lambda r: r["estimated_profit_auec"], reverse=True)
        return {
            "cargo_scu": scu_cap,
            "budget_auec": budget,
            "live_uex_connected": live_ok,
            "routes": ranked[:4],
        }
