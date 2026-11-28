//! Immutable SQLite Trigger-Locked Star Citizen Lore, Ship, Mining & System Codex.

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CodexEntry {
    pub id: String,
    pub category: String,
    pub title: String,
    pub keywords: String,
    pub content: String,
}

pub const CODEX_SEED: &[(&str, &str, &str, &str, &str)] = &[
    ("codex_stanton_overview", "systems", "Stanton Star System", "stanton hurston crusader arccorp microtech uee",
     "Stanton is a 4-planet UEE super-Earth system owned by four megacorporations: Hurston (Lorville), Crusader (Orison), ArcCorp (Area18), and microTech (New Babbage). Comms Arrays cover legal space; Grim HEX in Yela's asteroid belt is an unmonitored outlaw haven."),
    ("codex_pyro_overview", "systems", "Pyro Star System", "pyro bloom monolith checkmate ruin station solar flare gangs",
     "Pyro is a lawless, flare-scorched system accessed via the Stanton-Pyro Jump Point Gateway. Key hubs include Checkmate Station, Orbituary, Ruin Station, and Bloom. Expect zero UEE Comm Array protection, hostile gangs (Rough & Ready, Citizens for Prosperity, Headhunters, XenoThreat), and long Quantum legs requiring high-capacity drives."),
    ("codex_nyx_overview", "systems", "Nyx Star System", "nyx levski delamar glaciem ring jump point",
     "Nyx is an unclaimed frontier system centered on the Glaciem Ring asteroid belt and the Delamar / Levski free-people settlement, linked via Jump Points to Pyro and Castra."),
    ("codex_master_modes", "flight", "Master Modes (SCM vs NAV)", "master modes scm nav quantum shields weapons",
     "In Star Citizen Master Modes, switching to NAV (Quantum/Flight) mode intentionally drops shields to 0% and disables ship weapons to power the Quantum Drive. Switching back to SCM restores weapons and begins recharging shields. Zero shields in NAV mode is normal flight physics, NOT hull damage."),
    ("codex_quantanium_mining", "mining", "Quantanium Volatility & Extraction", "quantanium mining timer 15 minutes explode refinery",
     "Raw Quantanium ore is violently unstable and detonates roughly 15 minutes after extraction into a Prospector or ARGO MOLE saddlebag. High-G impacts accelerate instability. Sprint immediately to a refinery Lagrange station (CRU-L1, ARC-L1, HUR-L1, MIC-L1) and store the ship at ASOP to halt decay."),
    ("codex_mining_lasers", "mining", "Mining Lasers, Modules & Gadgets", "helix lancet hofstede klein sabir boremax stampede surge optimum",
     "Helix I/II offers maximum power and optimal window boost; Hofstede eases instability; Lancet/Klein balance resistance. Active modules (Surge, Stampede) spike laser energy; passive modules (Rieger-C3, Focus III) widen stability. Deployable Sabir gadgets slash rock resistance by ~50%."),
    ("codex_refinery_methods", "mining", "Refinery Processing Methods", "dinyx ferron cormack pyrometric refinery yield time",
     "Dinyx Solventation gives maximum yield (~90%+) at the lowest cost with long processing times. Ferron Exchange balances high yield with moderate speed. Cormack and Pyrometric Chromalysis finish fast at lower yield."),
    ("codex_radar_signatures", "sensors", "Radar RS Signatures (Asteroid & Deposit Detection)", "radar signature rs 1700 1800 1900 2000 salvage panels quantanium gems",
     "Multiples of 2000 RS indicate space salvage panels (high-yield RMC/CM). Multiples of 1700/1800/1900/1660 typically mark mineable asteroid clusters (Q-Type, C-Type, M-Type, S-Type). ROC-mineable gems (Hadanite, Aphorite, Dolivine) appear at close range as diamond markers (~620 multiples)."),
    ("codex_ships_rsi", "ships", "RSI Fleet (Zeus Mk II, Constellation, Galaxy, Polaris, Perseus)", "rsi zeus mk ii es cl mr constellation taurus andromeda galaxy polaris perseus",
     "RSI ships span the Zeus Mk II (ES explorer, CL 128 SCU hauler, MR bounty), Constellation Taurus/Andromeda gunship-freighters, modular RSI Galaxy, Perseus twin-S7 anti-subcapital gunboat, and Polaris torpedo corvette."),
    ("codex_ships_drake", "ships", "Drake Interplanetary Fleet (Cutlass, Corsair, Vulture, Caterpillar, Ironclad)", "drake cutlass black blue red corsair vulture caterpillar ironclad buccaneer",
     "Drake builds rugged, high-firepower frontier hulls: Cutlass Black multi-role, Corsair heavy explorer-gunship (4xS5+2xS4 pilot DPS), Vulture solo salvage, Caterpillar 576 SCU modular hauler, and Ironclad armored cargo."),
    ("codex_ships_aegis_anvil", "ships", "Aegis & Anvil Combat Fleet", "aegis gladius sabre vanguard avenger titan eclipse hammerhead anvil arrow f7a hornet f8c carrack",
     "Aegis fields the Gladius light fighter, Sabre stealth fighter, Vanguard heavy fighters, Avenger Titan starter, Eclipse S9 stealth bomber, and Hammerhead gunship. Anvil fields the Arrow, F7A/F7C Hornet Mk II, F8C Lightning, C8R Pisces medical, and Carrack deep-space expedition vessel."),
    ("codex_ships_crusader_misc", "ships", "Crusader, MISC & Argo Industrial/Cargo Fleet", "crusader c2 m2 hercules spirit c1 mercury star runner misc prospector hull c freelancer argo mole raft",
     "Crusader C2 Hercules hauls 696 SCU; Spirit C1 hauls 64 SCU; MSR runs data/cargo. MISC builds the Prospector solo miner, Starlancer MAX, Freelancer MAX, and Hull-C (4,608 SCU external spindles). ARGO builds the multi-crew MOLE miner and RAFT 96 SCU container hauler."),
    ("codex_crimestat_klescher", "law", "CrimeStat & Klescher Rehabilitation (Aberdeen)", "crimestat cs1 cs2 cs3 cs4 cs5 klescher aberdeen prison merits hadanite o2 kiosk",
     "CS1–CS2 fines can be paid at terminals; CS3+ triggers bounty hunters and Security Post Kareah (SPK) Tigerclaw hacking or Klescher Rehabilitation on Aberdeen (Hurston). Inside Klescher, O2 repair missions yield ~3,000–5,000 merits and Hadanite gems yield 600 merits each (60 merits = 1 minute off sentence)."),
    ("codex_30k_recovery", "survival", "30k Server Error & Replication Layer Recovery", "30k server error replication layer stall recovery alt f4",
     "In Star Citizen 4.x, the Replication Layer isolates server crashes: when a DGS crashes, your client enters Server Error recovery (usually 60–180 seconds) while a fresh DGS spins up. DO NOT Alt+F4 during a stall — wait for shard handoff so your ship and cargo survive intact."),
    ("codex_countermeasures", "combat", "Missiles, Decoys & Noise Fields", "missile lock decoy noise flare chaff em ir cs",
     "EM, IR, and CS missiles are spoofed by bursting Decoys (H key; tap/hold to burst multiple decoys for larger ship cross-sections). Noise (J key) deploys an electronic cloud that breaks active radar locks and masks your signature while repositioning."),
    ("codex_medical_rescue", "medical", "Medical Tiers & Rescue Beacons", "medical tier 1 2 3 medgun hemozal nursa ursa medivac cutlass red c8r apollo",
     "MedPens/MedGuns stabilize bleeding and revive incapacitated pilots. Tier 3 beds (C8R Pisces, Cutlass Red, Ursa Medivac/Nursa) heal Tier 3 minor injuries and act as local respawn points; Tier 2 (Carrack, 890 Jump) heals T2; Tier 1 hospitals (cities/stations) heal severe T1 trauma."),
    ("codex_trade_commodities", "trade", "High-Margin Commodity & Hauling Loops", "trade cargo gold beryl rmc recycled material composite taranite agricium laranite auec",
     "Top legal cargo staples include Gold, Beryl, Agricium, Titanium, and Scrap; salvage ships produce Recycled Material Composite (RMC) and Construction Materials (CM). Always verify Mo.Trader's 0.5% transfer fee when splitting multi-crew proceeds."),
    ("codex_salvage_mechanics", "salvage", "Hull Scraping & Structural Salvage", "salvage rmc cm fracture disintegrate vulture reclaimer abrade cinch",
     "Hull scraping with Abrade/Cinch heads strips Recycled Material Composite (RMC) cleanly. Structural Salvage fractures a derelict hull and disintegrates it into Construction Materials (CM) stored in the ship buffer before printing SCU boxes."),
    ("codex_jump_points", "navigation", "Jump Point Transit Protocol", "jump point gateway tunnel stanton pyro nyx alignment spool",
     "To cross between Stanton, Pyro, and Nyx: align with the Jump Point Gateway station, enter NAV Quantum mode, engage the Jump Drive near the tunnel aperture, and keep your nose centered inside the shifting green stability rings during transit."),
    ("codex_aether_eac_safety", "system", "AETHER EAC Safety & Privacy Invariants", "eac easy anti cheat safe privacy encrypted lobby grpc gamelog",
     "AETHER is 100% Easy Anti-Cheat safe: it NEVER injects DLLs or reads Star Citizen process memory. It relies strictly on read-only Game.log, actionmaps.xml, native HID joystick input, and CIG's official local gRPC Telemetry API (127.0.0.1:2942). Encrypted Squad Lobbies share numeric ship states only and never leak private AI chats."),
];

pub fn init_codex_schema_and_seed(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS sc_codex (
            id TEXT PRIMARY KEY,
            category TEXT NOT NULL,
            title TEXT NOT NULL,
            keywords TEXT NOT NULL,
            content TEXT NOT NULL
        );
        CREATE VIRTUAL TABLE IF NOT EXISTS sc_codex_fts USING fts5(
            id UNINDEXED,
            category,
            title,
            keywords,
            content
        );
        ",
    )?;

    let existing: i64 = conn.query_row("SELECT COUNT(*) FROM sc_codex", [], |r| r.get(0))?;
    if existing < CODEX_SEED.len() as i64 {
        // Temporarily ensure triggers are not blocking initial seed
        conn.execute_batch(
            "
            DROP TRIGGER IF EXISTS sc_codex_no_update;
            DROP TRIGGER IF EXISTS sc_codex_no_delete;
            ",
        )?;
        for (id, cat, title, kw, content) in CODEX_SEED {
            let changed = conn.execute(
                "INSERT OR IGNORE INTO sc_codex (id, category, title, keywords, content) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![id, cat, title, kw, content],
            )?;
            if changed > 0 {
                conn.execute(
                    "INSERT INTO sc_codex_fts (id, category, title, keywords, content) VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![id, cat, title, kw, content],
                )?;
            }
        }
    }

    // Lock the Star Citizen Codex strictly immutable at the SQLite engine level!
    conn.execute_batch(
        "
        CREATE TRIGGER IF NOT EXISTS sc_codex_no_update
        BEFORE UPDATE ON sc_codex
        BEGIN
            SELECT RAISE(ABORT, 'Star Citizen Codex is strictly immutable and cannot be modified.');
        END;
        CREATE TRIGGER IF NOT EXISTS sc_codex_no_delete
        BEFORE DELETE ON sc_codex
        BEGIN
            SELECT RAISE(ABORT, 'Star Citizen Codex is strictly immutable and cannot be deleted.');
        END;
        ",
    )?;
    Ok(())
}

pub fn count_codex(conn: &Connection) -> usize {
    conn.query_row("SELECT COUNT(*) FROM sc_codex", [], |r| r.get::<_, i64>(0))
        .unwrap_or(0) as usize
}

pub fn list_codex(conn: &Connection, limit: usize) -> Vec<CodexEntry> {
    let Ok(mut stmt) = conn.prepare("SELECT id, category, title, keywords, content FROM sc_codex ORDER BY category, title LIMIT ?1") else {
        return Vec::new();
    };
    stmt.query_map(params![limit as i64], |r| {
        Ok(CodexEntry {
            id: r.get(0)?,
            category: r.get(1)?,
            title: r.get(2)?,
            keywords: r.get(3)?,
            content: r.get(4)?,
        })
    })
    .map(|rows| rows.filter_map(Result::ok).collect())
    .unwrap_or_default()
}

pub fn search_codex(conn: &Connection, query: &str, top_k: usize) -> Vec<CodexEntry> {
    let tokens: Vec<String> = query
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() >= 2)
        .map(|w| format!("\"{}\"*", w.to_lowercase()))
        .take(8)
        .collect();
    if tokens.is_empty() {
        return list_codex(conn, top_k);
    }
    let fts_query = tokens.join(" OR ");
    let Ok(mut stmt) = conn.prepare(
        "SELECT c.id, c.category, c.title, c.keywords, c.content
         FROM sc_codex_fts f
         JOIN sc_codex c ON c.id = f.id
         WHERE sc_codex_fts MATCH ?1
         ORDER BY bm25(sc_codex_fts) ASC
         LIMIT ?2",
    ) else {
        return Vec::new();
    };
    stmt.query_map(params![fts_query, top_k as i64], |r| {
        Ok(CodexEntry {
            id: r.get(0)?,
            category: r.get(1)?,
            title: r.get(2)?,
            keywords: r.get(3)?,
            content: r.get(4)?,
        })
    })
    .map(|rows| rows.filter_map(Result::ok).collect())
    .unwrap_or_default()
}
