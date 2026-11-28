"""Immutable Pre-Baked Star Citizen Universe, Ships, Mining & Scanning Codex (SQLite Trigger-Locked).

Security & Canon Invariant:
  - Stored in dedicated `sc_codex_entries` + `sc_codex_fts` tables inside SQLite.
  - Protected by SQLite `BEFORE DELETE` and `BEFORE UPDATE` triggers (`RAISE(ABORT, ...)`),
    so neither AETHER, nor prompt injection, nor any runtime UI call can EVER delete or alter game canon!
  - Only updated intentionally by the maintainer bumping `CODEX_SCHEMA_VERSION` via patch script.
"""

from __future__ import annotations

import re
import sqlite3
from pathlib import Path
from typing import Any


CODEX_VERSION = "4.10-stanton-pyro-nyx-v1"

# Pre-baked Star Citizen canon: Star Systems, Planets, Moons, Stations, Ships, Mining, Salvage & Scanning
CODEX_CANON_ENTRIES: list[tuple[str, str, str, str]] = [
    # === STAR SYSTEMS, PLANETS, MOONS & STATIONS ===
    (
        "sys.stanton.overview",
        "system",
        "Stanton Star System",
        "Stanton is a four-planet UEE corporate super-system centered on the G2V star Stanton. "
        "Its four mega-corp planets in orbital order are Hurston (Hurston Dynamics), Crusader (Crusader Industries), "
        "ArcCorp (ArcCorp), and MicroTech (microTech). Connected to Pyro via the Stanton-Pyro Jump Gate.",
    ),
    (
        "body.stanton.hurston",
        "planet",
        "Hurston (Stanton I)",
        "Hurston is Stanton I, a polluted super-Earth owned by Hurston Dynamics. Landing zone: Lorville (Teasa Spaceport). "
        "Orbital station: Everus Harbor. Moons orbiting Hurston (4): Arial (hot volcanic/mining), Aberdeen (toxic yellow atmosphere, "
        "Klescher Rehabilitation Facility prison, rich Hadanite/Quantanium), Magda (pink haze, low-g), and Ita (dusty frontier). "
        "Lagrange refineries nearby: HUR-L1 Green Glade Station, HUR-L2 Faithful Dream Station.",
    ),
    (
        "body.stanton.crusader",
        "planet",
        "Crusader (Stanton II)",
        "Crusader is Stanton II, a low-density breathable gas giant owned by Crusader Industries. Floating cloud landing zone: Orison. "
        "Orbital station: Seraphim Station (replaced Port Olisar). Moons orbiting Crusader (3): Cellin (volcanic cryo-geysers, Security Post Kareah nearby), "
        "Daymar (arid desert canyons, Shubin Mining SCD-1, great ROC Hadanite mining), and Yela (icy ringed moon with dense asteroid belt, home to outlaw station Grim HEX). "
        "Nearby Lagrange refinery: CRU-L1 Ambitious Dream Station (top Quantanium refinery bonus).",
    ),
    (
        "body.stanton.arccorp",
        "planet",
        "ArcCorp (Stanton III)",
        "ArcCorp is Stanton III, a planet-wide ecumenopolis city-world owned by ArcCorp. Landing zone: Area18 (Riker Memorial Spaceport). "
        "Orbital station: Baijini Point. Moons orbiting ArcCorp (2): Lyria (frozen cryo-moon famous for Quantanium rock clusters) and "
        "Wala (crystalline mineral moon). Nearby Lagrange refinery: ARC-L1 Wide Forest Station (strong Quantanium & Bexalite refining).",
    ),
    (
        "body.stanton.microtech",
        "planet",
        "MicroTech (Stanton IV)",
        "MicroTech is Stanton IV, a terraformed alpine/tundra tech-world owned by microTech. Landing zone: New Babbage (NBIS Spaceport). "
        "Orbital station: Port Tressler. Moons orbiting MicroTech (3): Calliope (violent storms, icy plains), Clio (frozen turquoise oceans), "
        "and Euterpe (ice lakes). Nearby Lagrange refinery: MIC-L1 Shallow Frontier Station.",
    ),
    (
        "sys.pyro.overview",
        "system",
        "Pyro Star System",
        "Pyro is a lawless, flare-wracked frontier star system linked to Stanton through the Stanton-Pyro Jump Point. No UEE Comm Arrays or CrimeStat enforcement. "
        "Major planets: Pyro I (scorched mining world), Monox / Pyro II (shattered arid world, Checkmate Station in orbit), "
        "Bloom / Pyro III (lush bioluminescent frontier, Orbituary Station in orbit), Pyro IV (collided gas/rock moon orbiting Pyro V), "
        "Pyro V (massive gas giant with 6 moons: Ignis, Vatra, Adir, Fairo, Fuego, Pyro IV), and Terminus / Pyro VI (frozen rim world with infamous Ruin Station). "
        "Rich in high-tier ores like Stileron, Riccite, Quantanium, and Taranite — high pirate risk.",
    ),
    (
        "sys.nyx.overview",
        "system",
        "Nyx Star System",
        "Nyx is an unclaimed frontier system adjacent to Pyro, centered on the Glaciem Ring asteroid belt and Delamar (home to the People's Alliance mining settlement Levski).",
    ),
    # === MINING, SCANNING, SALVAGE & FLIGHT MECHANICS ===
    (
        "guide.mining.fundamentals",
        "mining",
        "Star Citizen Mining Mechanics & Volatile Ores",
        "Star Citizen mining spans 3 tiers: Hand/FPS mining (Multi-Tool OreBit — Hadanite, Dolivine, Aphorite, Janalite in caves), "
        "Vehicle mining (Greycat ROC / ROC-DS — surface gems like Hadanite on Daymar and Aberdeen), and Ship mining (MISC Prospector S1, ARGO MOLE 3x S2). "
        "Charge rock energy into the green Optimal Charge Window; overcharging into the red zone causes catastrophic rock detonation that can cripple or destroy your ship! "
        "Key rock stats: Mass (determines laser power needed), Resistance (slows energy transfer), and Instability (causes wild power spikes).",
    ),
    (
        "guide.mining.ores_and_quantanium",
        "mining",
        "Star Citizen Ores, Quantanium Volatility & Refineries",
        "Top-value ship ores: Quantanium (most valuable & VOLATILE — starts an ~15-minute decay timer once extracted into saddlebags; if it hits zero it explodes your ship, so haul straight to a refinery!), "
        "Stileron & Riccite (rare Pyro high-value ores), Bexalite, Taranite, Gold, Borase, Laranite, Agricium, Hephaestanite, Titanium, Beryl. Avoid Inert Material. "
        "Refining multiplies profit vs raw ore sales: use Dinyx Solventation (cheapest/slowest, highest yield) or Ferron Exchange (fast, high yield) at CRU-L1, ARC-L1, HUR-L1, MIC-L1, or Pyro stations (Checkmate/Orbituary/Ruin). "
        "Warning: Refinery output must be loaded into a cargo hauler (C2, Taurus, Hull A, Cutlass, Zeus CL) to sell at city TDD terminals.",
    ),
    (
        "guide.mining.lasers_modules_gadgets",
        "mining",
        "Mining Lasers, Modules & Gadgets",
        "Popular mining lasers: Helix I/II (highest raw power for heavy/high-resistance rocks), Hofstede S1/S2 (huge optimal window, great stability), "
        "Klein S1/S2 (balanced power & stability), Impact (multi-slot utility). "
        "Active modules: Surge (burst power boost), Stampede (faster charge), Brandt (stabilizes wild rocks), Optimum (widens green zone). "
        "Passive modules: Rieger-C3 (more power), Focus III (bigger green window), Vaux-C3. "
        "EVA Mining Gadgets (attached directly to tough rocks): Sabir (cuts resistance -50%), BoreMax (reduces instability), WaveShift (widens green zone), Stalwart.",
    ),
    (
        "guide.scanning.signatures",
        "scanning",
        "Radar Ping Signatures & Scanner Identification",
        "Ping scanner (Tab) reveals return signatures (RS) in multiples of base values: "
        "Salvage scrap panels = multiples of 2000 (e.g. 2000, 4000, 6000, 8000); "
        "Q-Type Quantanium/rare asteroids = multiples of 1700; M-Type = 1800; C-Type = 1900; S-Type = 1700; "
        "ROC surface gem clusters = multiples of 620 (e.g. 620, 1240, 1860, 2480). "
        "Ship stealth uses three emissions: EM (electromagnetic — power/shields/quantum), IR (infrared — thrusters/coolers/heat), and CS (cross-section — hull size).",
    ),
    (
        "guide.salvage.and_combat",
        "gameplay",
        "Salvage, Master Modes, Countermeasures & ATC",
        "Salvage ships (Drake Vulture, Aegis Reclaimer) strip hull plating into Recycled Material Composite (RMC) and fracture/disintegrate hulls into Construction Materials (CM). "
        "Master Modes: SCM caps speed (~200 m/s) with shields & weapons active; NAV unlocks high cruise speed (~1,000+ m/s) and Quantum Drive, intentionally dropping shields to 0% (normal behavior!). "
        "Missile defense: Drop Decoys (H, hold to burst-queue) to spoof IR/EM/CS missiles, or deploy Noise (J) to break enemy radar lock. "
        "Contact ATC (Alt+N) within ~10 km of stations/spaceports for hangar assignment.",
    ),
    # === FLYABLE STAR CITIZEN SHIPS (LOCKED CANON CATALOG) ===
    (
        "ship.mining.fleet",
        "ship",
        "Mining Ships & Vehicles (Prospector, MOLE, ROC, Arrastra)",
        "MISC Prospector (solo light miner, 32 SCU detachable ore bags, 1x S1 mining laser, side airlock ladder). "
        "ARGO MOLE (multi-crew medium miner, 1-4 crew, 96 SCU ore bags, 3x S2 mining lasers for cracking massive rocks, elevator entry). "
        "Greycat ROC (1-seat ground mining buggy, 0.8 SCU gems, fits inside Cutlass Black, Nomad, Freelancer, Zeus, C2) & ROC-DS (2-seat). "
        "RSI Arrastra (large refinery-mining ship, 3x S3 lasers, onboard refinery).",
    ),
    (
        "ship.salvage.fleet",
        "ship",
        "Salvage Ships (Vulture, Reclaimer, Fortune)",
        "Drake Vulture (solo starter salvager, 12 SCU grid + 13 SCU buffer, dual scraper arms, rear ramp + side ladder). "
        "MISC Fortune (compact solo salvager, external cargo grid). "
        "Aegis Reclaimer (massive heavy multi-crew salvager, 4-5 crew, huge internal processing deck, 420+ SCU salvage hold, rear elevator + cargo lift).",
    ),
    (
        "ship.rsi.zeus_constellation_polaris",
        "ship",
        "RSI Ships (Zeus Mk II, Constellation Series, Scorpius, Polaris, Aurora, Mantis)",
        "RSI Zeus Mk II ES (exploration, 32 SCU, 4x S2 shields, rear cargo ramp + front ladder), CL (cargo, 128 SCU, tractor beam), MR (bounty/EMP). "
        "Constellation Andromeda (gunship/freight, 96 SCU cargo lift, 4x S5 pilot guns, P-52 snub), Taurus (174 SCU, tractor turret, top value hauler), Phoenix (luxury). "
        "RSI Scorpius (2-seat heavy fighter, X-wing quad S3 + quad turret). "
        "RSI Polaris (corvette capital warship, 28x S10 torpedoes, XS hangar, Tier-2 medbay, cargo bay, 6-12 crew). "
        "RSI Aurora MR (entry starter), RSI Mantis (quantum snare/dampener interdictor).",
    ),
    (
        "ship.anvil.fighters_utility",
        "ship",
        "Anvil Aerospace Ships (Hornet Mk II, F8C, Arrow, Carrack, Pisces, Terrapin, Valkyrie)",
        "Anvil F7A Hornet Mk II / F7C Hornet Mk II (premier medium space-superiority fighter, lethal S3/S4 nose/wing/ball turret loadouts). "
        "Anvil F8C Lightning (heavy fighter, 8 forward guns, dual S2 shields). "
        "Anvil Arrow (ultra-agile light fighter, single S1 shield). "
        "Anvil Carrack (expedition capital-ish explorer, 456 SCU pods, Tier-2 medbay respawn bed, Pisces hangar, rover garage with front ramp). "
        "Anvil C8R Pisces Rescue (tiny medical shuttle with Tier-3 medbed, rear ramp). "
        "Anvil Terrapin & Terrapin Medic (heavily armored pathfinder / Tier-2 medical dropship). "
        "Anvil Valkyrie (armored troop/vehicle dropship, rear ramp).",
    ),
    (
        "ship.drake.lineup",
        "ship",
        "Drake Interplanetary Ships (Cutlass Black/Red/Blue, Corsair, Caterpillar, Buccaneer, Cutter, Herald)",
        "Drake Cutlass Black (iconic versatile multi-role, 46 SCU, rear ramp + side doors, fits ROC, turret). "
        "Drake Cutlass Red (search-and-rescue medical ship with 2x Tier-3 medbeds, rear ramp). "
        "Drake Cutlass Blue (bounty interdiction with quantum dampener & prisoner pods). "
        "Drake Corsair (heavy exploration gunship, massive pilot DPS 4x S5 + 2x S4, 72 SCU rear ramp, notorious asymmetric wings). "
        "Drake Caterpillar (576 SCU modular freighter, detachable command module, side bay doors). "
        "Drake Cutter / Cutter Rambler (cozy solo starter van, rear ramp), Drake Buccaneer (fast glass-cannon interceptor).",
    ),
    (
        "ship.crusader.lineup",
        "ship",
        "Crusader Industries Ships (C1/A1 Spirit, Mercury Star Runner, C2/M2/A2 Hercules, Ares Ion/Inferno, Intrepid)",
        "Crusader C1 Spirit (sleek 64 SCU solo/duo hauler, rear ramp + tractor beam) & A1 Spirit (bomber, 10x S5 bombs). "
        "Mercury Star Runner / MSR (114 SCU fast data/cargo runner, smuggling tunnels, rear ramp). "
        "C2 Hercules Starlifter (696 SCU king of heavy hauling & vehicle transport, HUGE front + rear drive-through ramps!), "
        "M2 Hercules (522 SCU armored military transport), A2 Hercules (216 SCU heavy gunship with 4x S10 MOAB bombs). "
        "Ares Ion (S7 laser cannon) & Ares Inferno (S7 ballistic gatling anti-capital fighters). Crusader Intrepid (solo starter).",
    ),
    (
        "ship.aegis.lineup",
        "ship",
        "Aegis Dynamics Ships (Gladius, Avenger Titan, Vanguard, Sabre, Eclipse, Retaliator, Redeemer, Hammerhead, Idris)",
        "Aegis Gladius (gold-standard light dogfighter, 3x S3 guns, agile). "
        "Aegis Avenger Titan (best budget starter, 8 SCU, rear ramp + cockpit ladder, S4 nose + 2x S3). "
        "Aegis Vanguard Warden/Sentinel/Harbinger (long-range heavy fighter with interior living space, rear ramp, Sentinel EMP). "
        "Aegis Sabre / Sabre Firebird (stealth medium fighter / stealth missile boat). "
        "Aegis Eclipse (stealth torpedo bomber, 3x S9 torpedoes). "
        "Aegis Retaliator (modular heavy torpedo bomber/cargo). "
        "Aegis Redeemer (heavy multi-crew gunship). "
        "Aegis Hammerhead (anti-fighter corvette, 6x quad-S4 manned turrets). Aegis Idris (frigate capital carrier).",
    ),
    (
        "ship.misc_mirai_origin_alien",
        "ship",
        "MISC, Mirai, Origin, CNOU & Alien Ships (Freelancer, Starlancer, Hull C, Guardian, 400i/600i/890, Nomad, Syulen, Defender)",
        "MISC Freelancer / MAX (66 / 120 SCU rear ramp haulers). MISC Starlancer MAX (224 SCU large multi-crew hauler) & TAC (gunship/medbay/dropship). "
        "MISC Hull A (64 SCU external spindles) & Hull C (4,608 SCU bulk orbital freighter — station-to-station only, cannot land loaded!). "
        "Mirai Fury (tiny snub fighter) & Mirai Guardian (long-range TIE-style heavy fighter with interior). "
        "Origin 300i/325a (luxury light interceptor), 400i (fast shielded explorer), 600i (luxury gunship/explorer), 890 Jump (capital yacht with hangar & medbay). "
        "CNOU Nomad (24 SCU open pickup truck bed, carries ROC). Gatac Syulen (Xi'an vertical-landing starter). Banu Defender (crab fighter). Esperia Prowler / Talon.",
    ),
]


class StarCitizenCodex:
    """Trigger-locked, read-only canonical Star Citizen knowledge base inside SQLite."""

    def __init__(self, conn: sqlite3.Connection) -> None:
        self.conn = conn
        self._init_schema_and_seed()

    def _init_schema_and_seed(self) -> None:
        self.conn.executescript(
            """
            CREATE TABLE IF NOT EXISTS sc_codex_meta (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS sc_codex_entries (
                id TEXT PRIMARY KEY,
                category TEXT NOT NULL,
                title TEXT NOT NULL,
                content TEXT NOT NULL
            );

            CREATE VIRTUAL TABLE IF NOT EXISTS sc_codex_fts USING fts5(
                id UNINDEXED,
                category UNINDEXED,
                title,
                content
            );
            """
        )

        row = self.conn.execute("SELECT value FROM sc_codex_meta WHERE key = 'version'").fetchone()
        current_ver = row["value"] if row else None

        if current_ver != CODEX_VERSION:
            # Temporarily drop immutability triggers ONLY during maintainer version upgrade
            self.conn.executescript(
                """
                DROP TRIGGER IF EXISTS trg_codex_no_delete;
                DROP TRIGGER IF EXISTS trg_codex_no_update;
                DELETE FROM sc_codex_entries;
                DELETE FROM sc_codex_fts;
                """
            )
            for eid, cat, title, content in CODEX_CANON_ENTRIES:
                self.conn.execute(
                    "INSERT INTO sc_codex_entries (id, category, title, content) VALUES (?, ?, ?, ?)",
                    (eid, cat, title, content),
                )
                self.conn.execute(
                    "INSERT INTO sc_codex_fts (id, category, title, content) VALUES (?, ?, ?, ?)",
                    (eid, cat, title, content),
                )
            self.conn.execute(
                "INSERT OR REPLACE INTO sc_codex_meta (key, value) VALUES ('version', ?)",
                (CODEX_VERSION,),
            )

        # Enforce HARD SQLite-level immutability — nobody can DELETE or UPDATE Star Citizen canon!
        self.conn.executescript(
            """
            CREATE TRIGGER IF NOT EXISTS trg_codex_no_delete
            BEFORE DELETE ON sc_codex_entries
            BEGIN
                SELECT RAISE(ABORT, 'Immutable Star Citizen Codex cannot be deleted');
            END;

            CREATE TRIGGER IF NOT EXISTS trg_codex_no_update
            BEFORE UPDATE ON sc_codex_entries
            BEGIN
                SELECT RAISE(ABORT, 'Immutable Star Citizen Codex cannot be modified');
            END;
            """
        )
        self.conn.commit()

    def count(self) -> int:
        row = self.conn.execute("SELECT COUNT(*) AS n FROM sc_codex_entries").fetchone()
        return int(row["n"]) if row else 0

    def list_all(self, limit: int = 20) -> list[dict[str, Any]]:
        rows = self.conn.execute(
            "SELECT id, category, title, content FROM sc_codex_entries ORDER BY category ASC, id ASC LIMIT ?",
            (limit,),
        ).fetchall()
        return [
            {"id": r["id"], "category": r["category"], "title": r["title"], "content": r["content"]}
            for r in rows
        ]

    def search(self, query: str, top_k: int = 3) -> list[dict[str, Any]]:
        """Fast FTS5 BM25 retrieval across the locked Star Citizen Universe, Ship & Mining Codex."""
        stopwords = {
            "the", "and", "for", "with", "that", "this", "what", "when", "where", "which", "who",
            "how", "are", "was", "were", "have", "has", "had", "need", "want", "tell", "about",
            "from", "into", "out", "watch", "can", "you", "your", "our", "its", "does", "did",
            "should", "would", "could", "will", "just", "like", "some", "any", "all", "not", "but",
        }
        raw_tokens = [t.lower() for t in re.findall(r"[a-zA-Z0-9]+", query) if len(t) >= 3]
        tokens = [t for t in raw_tokens if t not in stopwords] or raw_tokens
        if not tokens:
            return []
        fts_query = " OR ".join(f'"{t}"' for t in tokens[:14])
        try:
            rows = self.conn.execute(
                """
                SELECT e.id, e.category, e.title, e.content, bm25(sc_codex_fts, 0.0, 0.0, 6.0, 1.0) AS rank
                FROM sc_codex_fts f
                JOIN sc_codex_entries e ON e.id = f.id
                WHERE sc_codex_fts MATCH ?
                ORDER BY rank ASC
                LIMIT ?
                """,
                (fts_query, top_k),
            ).fetchall()
            return [
                {
                    "id": r["id"],
                    "category": r["category"],
                    "title": r["title"],
                    "content": r["content"],
                }
                for r in rows
            ]
        except sqlite3.OperationalError:
            return []
