//! SQLite FTS5 BM25 + 512d Hash-Vector RRF Hybrid Memory Store, Receipts, KOS Dossier & Pilot Logbook.

use crate::rag::codex::{count_codex, init_codex_schema_and_seed, list_codex, search_codex, CodexEntry};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

const VEC_DIM: usize = 512;

fn now_epoch() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

fn fnv1a_u32(s: &str) -> u32 {
    let mut h: u32 = 2166136261;
    for b in s.as_bytes() {
        h ^= *b as u32;
        h = h.wrapping_mul(16777619);
    }
    h
}

pub fn embed_512d(text: &str) -> Vec<f32> {
    let mut v = vec![0.0f32; VEC_DIM];
    let lower = text.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() >= 2)
        .collect();
    for w in &words {
        let idx = (fnv1a_u32(w) as usize) % VEC_DIM;
        v[idx] += 1.0;
        let bytes = w.as_bytes();
        if bytes.len() >= 3 {
            for tri in bytes.windows(3) {
                let s = String::from_utf8_lossy(tri);
                let tidx = (fnv1a_u32(&s) as usize) % VEC_DIM;
                v[tidx] += 0.35;
            }
        }
    }
    let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if norm > 1e-6 {
        for x in &mut v {
            *x /= norm;
        }
    }
    v
}

fn cosine(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() {
        return 0.0;
    }
    a.iter().zip(b.iter()).map(|(x, y)| x * y).sum()
}

fn vec_to_blob(v: &[f32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(v.len() * 4);
    for &f in v {
        out.extend_from_slice(&f.to_le_bytes());
    }
    out
}

fn blob_to_vec(b: &[u8]) -> Vec<f32> {
    b.chunks_exact(4)
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MemoryRecord {
    pub id: String,
    pub semantic_key: String,
    pub domain: String,
    pub truth_class: String,
    pub provenance: String,
    pub scope: String,
    pub content: String,
    pub confidence: f64,
    pub created_at: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bm25_rank: Option<usize>,
    #[serde(default)]
    pub vector_score: f32,
    #[serde(default)]
    pub rrf_score: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EconomyTerminalRow {
    pub terminal_id: i64,
    pub name: String,
    pub display_name: String,
    pub nickname: String,
    pub star_system: String,
    pub planet: String,
    pub moon: String,
    pub city: String,
    pub space_station: String,
    pub outpost: String,
    pub location_kind: String,
    pub is_nqa: bool,
    pub is_auto_load: bool,
    pub has_freight_elevator: bool,
    pub max_container_size: i64,
    pub is_player_owned: bool,
    pub updated_at: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EconomyPriceRow {
    pub commodity_key: String,
    pub terminal_key: String,
    pub commodity_name: String,
    pub terminal_name: String,
    pub terminal_id: i64,
    pub star_system: String,
    pub planet: String,
    pub location_kind: String,
    pub is_nqa: bool,
    pub is_auto_load: bool,
    pub container_sizes: String,
    pub uex_price_buy: f64,
    pub uex_price_sell: f64,
    pub uex_scu_buy: f64,
    pub uex_scu_sell_stock: f64,
    pub uex_updated_at: f64,
    pub uex_synced_at: f64,
    pub pilot_price_buy: Option<f64>,
    pub pilot_price_sell: Option<f64>,
    pub pilot_scu_available: Option<f64>,
    pub pilot_observed_at: Option<f64>,
    pub pilot_notes: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TradePlanRecord {
    pub id: String,
    pub status: String,
    pub title: String,
    pub ship_name: String,
    pub cargo_scu: i64,
    pub budget_auec: i64,
    pub starting_location: String,
    pub system_filter: String,
    pub allow_illegal: bool,
    pub max_risk: String,
    pub commodity_preference: String,
    pub num_legs: i64,
    pub legs_json: String,
    pub current_leg_index: i64,
    pub est_total_profit_auec: i64,
    pub est_total_minutes: f64,
    pub est_auec_per_hour: i64,
    pub realized_profit_auec: i64,
    pub created_at: f64,
    pub updated_at: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ApiSnapshotRow {
    pub source: String,
    pub fingerprint: String,
    pub version_label: String,
    pub snapshot_json: String,
    pub proto_text: String,
    pub updated_at: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ApiChangeEventRow {
    pub id: String,
    pub source: String,
    pub severity: String,
    pub change_kind: String,
    pub target_path: String,
    pub summary: String,
    pub old_value: String,
    pub new_value: String,
    pub detected_at: f64,
    pub acknowledged: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UniverseLocationRow {
    pub loc_key: String,
    pub name: String,
    pub aliases: String,
    pub kind: String,
    pub star_system: String,
    pub parent_body: String,
    pub orbit_anchor: String,
    pub has_quantum_marker: bool,
    pub has_refinery: bool,
    pub has_tdd: bool,
    pub has_clinic: bool,
    pub has_ship_rental: bool,
    pub has_cargo_deck: bool,
    pub is_armistice: bool,
    pub is_nqa: bool,
    pub pad_sizes: String,
    pub faction_or_owner: String,
    pub summary: String,
    pub source: String,
    pub updated_at: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UniverseVehicleRow {
    pub vehicle_key: String,
    pub name: String,
    pub manufacturer: String,
    pub role: String,
    pub size_class: String,
    pub pad_size_num: i32,
    pub length_m: f64,
    pub beam_m: f64,
    pub height_m: f64,
    pub cargo_scu: i64,
    pub crew_min: i32,
    pub crew_max: i32,
    pub is_ground_vehicle: bool,
    pub production_status: String,
    pub pledge_usd: f64,
    pub auec_price: i64,
    pub source: String,
    pub updated_at: f64,
}

pub fn normalize_econ_key(s: &str) -> String {
    s.trim()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

pub fn econ_location_tokens(s: &str) -> HashSet<String> {
    let mut out = HashSet::new();
    let low = s.to_lowercase();
    for raw in low.split(|c: char| !c.is_ascii_alphanumeric()) {
        if raw.is_empty() || matches!(raw, "the" | "at" | "in" | "on" | "of" | "to" | "for") {
            continue;
        }
        out.insert(raw.to_string());
        // Split alpha<->digit transitions so e.g. "area18" also yields "area" and "18"
        let bytes = raw.as_bytes();
        let mut start = 0usize;
        for i in 1..bytes.len() {
            let prev_digit = bytes[i - 1].is_ascii_digit();
            let cur_digit = bytes[i].is_ascii_digit();
            if prev_digit != cur_digit {
                let seg = &raw[start..i];
                if !seg.is_empty() {
                    out.insert(seg.to_string());
                }
                start = i;
            }
        }
        if start > 0 && start < raw.len() {
            out.insert(raw[start..].to_string());
        }
    }
    out
}

pub fn econ_location_match_score(query: &str, haystack_parts: &[&str]) -> i32 {
    let q_norm = normalize_econ_key(query);
    if q_norm.is_empty() {
        return 1;
    }
    let q_squished: String = q_norm.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    let q_tokens = econ_location_tokens(&q_norm);
    let combined = haystack_parts
        .iter()
        .filter(|s| !s.trim().is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join(" ");
    let h_norm = normalize_econ_key(&combined);
    let h_squished: String = h_norm.chars().filter(|c| c.is_ascii_alphanumeric()).collect();

    if haystack_parts.iter().any(|p| normalize_econ_key(p) == q_norm) {
        return 120;
    }
    if !q_squished.is_empty() && h_squished == q_squished {
        return 110;
    }
    if h_norm.contains(&q_norm) || (!q_squished.is_empty() && h_squished.contains(&q_squished)) {
        return 80;
    }
    if q_tokens.is_empty() {
        return 0;
    }
    let h_tokens = econ_location_tokens(&h_norm);
    let hits = q_tokens.iter().filter(|t| h_tokens.contains(*t)).count();
    if hits == q_tokens.len() {
        return 60 + (hits as i32 * 5);
    }
    if q_tokens.len() >= 2 && hits >= q_tokens.len() - 1 && hits >= 2 {
        return 30 + (hits as i32 * 4);
    }
    0
}

fn table_columns(conn: &Connection, table: &str) -> HashSet<String> {
    let mut cols = HashSet::new();
    let sql = format!("PRAGMA table_info({table})");
    if let Ok(mut stmt) = conn.prepare(&sql) {
        if let Ok(rows) = stmt.query_map([], |r| r.get::<_, String>(1)) {
            for name in rows.filter_map(Result::ok) {
                cols.insert(name.to_lowercase());
            }
        }
    }
    cols
}

pub struct MemoryStore {
    conn: Mutex<Connection>,
    legacy_memories: bool,
    legacy_memories_fts_has_skey: bool,
    legacy_kos: bool,
    legacy_refinery: bool,
    legacy_security_audit: bool,
}

impl MemoryStore {
    pub fn open(db_path: &str) -> rusqlite::Result<Self> {
        let conn = if db_path == ":memory:" {
            Connection::open_in_memory()?
        } else {
            if let Some(parent) = Path::new(db_path).parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            Connection::open(db_path)?
        };
        conn.execute_batch(
            "
            PRAGMA journal_mode=WAL;
            PRAGMA busy_timeout=5000;
            PRAGMA synchronous=NORMAL;
            CREATE TABLE IF NOT EXISTS memories (
                id TEXT PRIMARY KEY,
                semantic_key TEXT UNIQUE,
                domain TEXT NOT NULL,
                truth_class TEXT NOT NULL,
                provenance TEXT NOT NULL,
                scope TEXT NOT NULL DEFAULT 'private',
                content TEXT NOT NULL,
                confidence REAL NOT NULL DEFAULT 0.9,
                embedding BLOB,
                created_at REAL NOT NULL
            );
            CREATE VIRTUAL TABLE IF NOT EXISTS memories_fts USING fts5(
                id UNINDEXED,
                domain,
                content
            );
            CREATE TABLE IF NOT EXISTS action_receipts (
                id TEXT PRIMARY KEY,
                action_id TEXT NOT NULL,
                parameters_json TEXT NOT NULL,
                status TEXT NOT NULL,
                reason TEXT NOT NULL,
                source TEXT NOT NULL,
                created_at REAL NOT NULL
            );
            CREATE TABLE IF NOT EXISTS security_audit (
                id TEXT PRIMARY KEY,
                event_type TEXT NOT NULL,
                detail TEXT NOT NULL,
                created_at REAL NOT NULL
            );
            CREATE TABLE IF NOT EXISTS friend_incidents (
                id TEXT PRIMARY KEY,
                friend_name TEXT NOT NULL,
                ship_name TEXT NOT NULL,
                incident_type TEXT NOT NULL,
                zone TEXT NOT NULL,
                summary TEXT NOT NULL,
                occurred_at REAL NOT NULL,
                followed_up INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE IF NOT EXISTS refinery_jobs (
                id TEXT PRIMARY KEY,
                station TEXT NOT NULL,
                ore_name TEXT NOT NULL,
                method TEXT NOT NULL,
                scu REAL NOT NULL,
                ready_at REAL NOT NULL,
                completed INTEGER NOT NULL DEFAULT 0,
                created_at REAL NOT NULL
            );
            CREATE TABLE IF NOT EXISTS pilot_logbook (
                id TEXT PRIMARY KEY,
                category TEXT NOT NULL,
                summary TEXT NOT NULL,
                auec_delta INTEGER NOT NULL DEFAULT 0,
                scu REAL NOT NULL DEFAULT 0,
                location TEXT NOT NULL DEFAULT '',
                created_at REAL NOT NULL
            );
            CREATE TABLE IF NOT EXISTS kos_dossier (
                handle_lower TEXT PRIMARY KEY,
                handle TEXT NOT NULL,
                reason TEXT NOT NULL,
                threat_level TEXT NOT NULL DEFAULT 'KOS',
                last_ship TEXT NOT NULL DEFAULT '',
                last_zone TEXT NOT NULL DEFAULT '',
                added_by TEXT NOT NULL DEFAULT 'pilot',
                sightings INTEGER NOT NULL DEFAULT 1,
                updated_at REAL NOT NULL
            );
            CREATE TABLE IF NOT EXISTS sc_components_cache (
                uuid TEXT PRIMARY KEY,
                category TEXT NOT NULL,
                size INTEGER NOT NULL,
                sub_type TEXT NOT NULL,
                name TEXT NOT NULL,
                json_data TEXT NOT NULL,
                updated_at REAL NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_sc_comp_cat ON sc_components_cache(category, size);
            CREATE TABLE IF NOT EXISTS sc_ships_cache (
                slug TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                class_name TEXT NOT NULL,
                json_data TEXT NOT NULL,
                updated_at REAL NOT NULL
            );
            CREATE TABLE IF NOT EXISTS ship_custom_loadout (
                ship_slug TEXT NOT NULL,
                group_id TEXT NOT NULL,
                item_uuid TEXT NOT NULL,
                item_json TEXT NOT NULL,
                updated_at REAL NOT NULL,
                PRIMARY KEY (ship_slug, group_id)
            );
            CREATE TABLE IF NOT EXISTS ship_shopping_list (
                id TEXT PRIMARY KEY,
                ship_slug TEXT NOT NULL,
                ship_name TEXT NOT NULL,
                slot_group TEXT NOT NULL,
                item_uuid TEXT NOT NULL,
                item_name TEXT NOT NULL,
                category TEXT NOT NULL,
                sub_type TEXT NOT NULL,
                size INTEGER NOT NULL,
                quantity INTEGER NOT NULL,
                unit_price_auec INTEGER NOT NULL,
                planet TEXT NOT NULL,
                shop_name TEXT NOT NULL,
                notes TEXT NOT NULL DEFAULT '',
                remind_on_arrival INTEGER NOT NULL DEFAULT 1,
                remind_at_epoch REAL,
                purchased INTEGER NOT NULL DEFAULT 0,
                created_at REAL NOT NULL
            );
            CREATE TABLE IF NOT EXISTS sc_vehicle_index (
                slug TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                class_name TEXT NOT NULL,
                manufacturer TEXT NOT NULL,
                role TEXT NOT NULL,
                size_class INTEGER NOT NULL DEFAULT 2,
                updated_at REAL NOT NULL
            );
            CREATE TABLE IF NOT EXISTS ship_installed_profile (
                ship_slug TEXT NOT NULL,
                ship_name TEXT NOT NULL,
                group_id TEXT NOT NULL,
                item_uuid TEXT NOT NULL,
                item_json TEXT NOT NULL,
                updated_at REAL NOT NULL,
                PRIMARY KEY (ship_slug, group_id)
            );
            CREATE TABLE IF NOT EXISTS shopping_reminder_sent (
                sig TEXT PRIMARY KEY,
                sent_at REAL NOT NULL
            );
            CREATE TABLE IF NOT EXISTS user_hangar_ships (
                ship_slug TEXT PRIMARY KEY,
                ship_name TEXT NOT NULL,
                nickname TEXT NOT NULL DEFAULT '',
                status TEXT NOT NULL DEFAULT 'STORED',
                claimed INTEGER NOT NULL DEFAULT 1,
                location TEXT NOT NULL DEFAULT '',
                destroyed_at REAL,
                destroyed_zone TEXT NOT NULL DEFAULT '',
                destroyed_reason TEXT NOT NULL DEFAULT '',
                claim_started_at REAL,
                claim_ready_at REAL,
                claim_expedited INTEGER NOT NULL DEFAULT 0,
                hardpoint_summary TEXT NOT NULL DEFAULT '',
                notes TEXT NOT NULL DEFAULT '',
                added_at REAL NOT NULL,
                updated_at REAL NOT NULL
            );
            CREATE TABLE IF NOT EXISTS ship_hardpoint_schema (
                ship_slug TEXT NOT NULL,
                group_id TEXT NOT NULL,
                label TEXT NOT NULL,
                category TEXT NOT NULL,
                slot_count INTEGER NOT NULL,
                min_size INTEGER NOT NULL,
                max_size INTEGER NOT NULL,
                exact_size_only INTEGER NOT NULL,
                stock_item_name TEXT NOT NULL DEFAULT '',
                updated_at REAL NOT NULL,
                PRIMARY KEY (ship_slug, group_id)
            );
            CREATE TABLE IF NOT EXISTS economy_terminals (
                terminal_id INTEGER PRIMARY KEY,
                name TEXT NOT NULL,
                display_name TEXT NOT NULL DEFAULT '',
                nickname TEXT NOT NULL DEFAULT '',
                star_system TEXT NOT NULL DEFAULT '',
                planet TEXT NOT NULL DEFAULT '',
                moon TEXT NOT NULL DEFAULT '',
                city TEXT NOT NULL DEFAULT '',
                space_station TEXT NOT NULL DEFAULT '',
                outpost TEXT NOT NULL DEFAULT '',
                location_kind TEXT NOT NULL DEFAULT 'outpost',
                is_nqa INTEGER NOT NULL DEFAULT 0,
                is_auto_load INTEGER NOT NULL DEFAULT 1,
                has_freight_elevator INTEGER NOT NULL DEFAULT 1,
                max_container_size INTEGER NOT NULL DEFAULT 32,
                is_player_owned INTEGER NOT NULL DEFAULT 0,
                updated_at REAL NOT NULL
            );
            CREATE TABLE IF NOT EXISTS economy_prices (
                commodity_key TEXT NOT NULL,
                terminal_key TEXT NOT NULL,
                commodity_name TEXT NOT NULL,
                terminal_name TEXT NOT NULL,
                terminal_id INTEGER NOT NULL DEFAULT 0,
                star_system TEXT NOT NULL DEFAULT '',
                planet TEXT NOT NULL DEFAULT '',
                location_kind TEXT NOT NULL DEFAULT 'outpost',
                is_nqa INTEGER NOT NULL DEFAULT 0,
                is_auto_load INTEGER NOT NULL DEFAULT 1,
                container_sizes TEXT NOT NULL DEFAULT '',
                uex_price_buy REAL NOT NULL DEFAULT 0,
                uex_price_sell REAL NOT NULL DEFAULT 0,
                uex_scu_buy REAL NOT NULL DEFAULT 0,
                uex_scu_sell_stock REAL NOT NULL DEFAULT 0,
                uex_updated_at REAL NOT NULL DEFAULT 0,
                uex_synced_at REAL NOT NULL DEFAULT 0,
                pilot_price_buy REAL,
                pilot_price_sell REAL,
                pilot_scu_available REAL,
                pilot_observed_at REAL,
                pilot_notes TEXT NOT NULL DEFAULT '',
                PRIMARY KEY (commodity_key, terminal_key)
            );
            CREATE INDEX IF NOT EXISTS idx_econ_prices_commodity ON economy_prices(commodity_key);
            CREATE INDEX IF NOT EXISTS idx_econ_prices_terminal ON economy_prices(terminal_key);
            CREATE INDEX IF NOT EXISTS idx_econ_prices_planet ON economy_prices(planet);
            CREATE TABLE IF NOT EXISTS economy_observations (
                id TEXT PRIMARY KEY,
                commodity_name TEXT NOT NULL,
                terminal_name TEXT NOT NULL,
                planet TEXT NOT NULL DEFAULT '',
                action_kind TEXT NOT NULL DEFAULT 'OBSERVE',
                price_buy REAL,
                price_sell REAL,
                scu REAL NOT NULL DEFAULT 0,
                total_auec INTEGER NOT NULL DEFAULT 0,
                notes TEXT NOT NULL DEFAULT '',
                observed_at REAL NOT NULL
            );
            CREATE TABLE IF NOT EXISTS trade_plans (
                id TEXT PRIMARY KEY,
                status TEXT NOT NULL DEFAULT 'PLANNING',
                title TEXT NOT NULL DEFAULT '',
                ship_name TEXT NOT NULL DEFAULT '',
                cargo_scu INTEGER NOT NULL DEFAULT 96,
                budget_auec INTEGER NOT NULL DEFAULT 500000,
                starting_location TEXT NOT NULL DEFAULT '',
                system_filter TEXT NOT NULL DEFAULT '',
                allow_illegal INTEGER NOT NULL DEFAULT 0,
                max_risk TEXT NOT NULL DEFAULT 'Medium',
                commodity_preference TEXT NOT NULL DEFAULT '',
                num_legs INTEGER NOT NULL DEFAULT 2,
                legs_json TEXT NOT NULL DEFAULT '[]',
                current_leg_index INTEGER NOT NULL DEFAULT 0,
                est_total_profit_auec INTEGER NOT NULL DEFAULT 0,
                est_total_minutes REAL NOT NULL DEFAULT 0,
                est_auec_per_hour INTEGER NOT NULL DEFAULT 0,
                realized_profit_auec INTEGER NOT NULL DEFAULT 0,
                created_at REAL NOT NULL,
                updated_at REAL NOT NULL
            );
            CREATE TABLE IF NOT EXISTS api_schema_snapshots (
                source TEXT PRIMARY KEY,
                fingerprint TEXT NOT NULL,
                version_label TEXT NOT NULL,
                snapshot_json TEXT NOT NULL,
                proto_text TEXT NOT NULL DEFAULT '',
                updated_at REAL NOT NULL
            );
            CREATE TABLE IF NOT EXISTS api_change_events (
                id TEXT PRIMARY KEY,
                source TEXT NOT NULL,
                severity TEXT NOT NULL,
                change_kind TEXT NOT NULL,
                target_path TEXT NOT NULL,
                summary TEXT NOT NULL,
                old_value TEXT NOT NULL DEFAULT '',
                new_value TEXT NOT NULL DEFAULT '',
                detected_at REAL NOT NULL,
                acknowledged INTEGER NOT NULL DEFAULT 0
            );
            CREATE INDEX IF NOT EXISTS idx_api_change_ack ON api_change_events(acknowledged, detected_at DESC);
            CREATE TABLE IF NOT EXISTS party_friends (
                friend_code TEXT PRIMARY KEY,
                nickname TEXT NOT NULL,
                last_callsign TEXT NOT NULL DEFAULT '',
                last_ship TEXT NOT NULL DEFAULT '',
                last_zone TEXT NOT NULL DEFAULT '',
                last_seen_at REAL NOT NULL DEFAULT 0,
                added_at REAL NOT NULL
            );
            CREATE TABLE IF NOT EXISTS universe_locations (
                loc_key TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                aliases TEXT NOT NULL DEFAULT '',
                kind TEXT NOT NULL DEFAULT 'poi',
                star_system TEXT NOT NULL DEFAULT 'Stanton',
                parent_body TEXT NOT NULL DEFAULT '',
                orbit_anchor TEXT NOT NULL DEFAULT '',
                has_quantum_marker INTEGER NOT NULL DEFAULT 1,
                has_refinery INTEGER NOT NULL DEFAULT 0,
                has_tdd INTEGER NOT NULL DEFAULT 0,
                has_clinic INTEGER NOT NULL DEFAULT 0,
                has_ship_rental INTEGER NOT NULL DEFAULT 0,
                has_cargo_deck INTEGER NOT NULL DEFAULT 0,
                is_armistice INTEGER NOT NULL DEFAULT 0,
                is_nqa INTEGER NOT NULL DEFAULT 0,
                pad_sizes TEXT NOT NULL DEFAULT '',
                faction_or_owner TEXT NOT NULL DEFAULT '',
                summary TEXT NOT NULL DEFAULT '',
                source TEXT NOT NULL DEFAULT 'builtin',
                updated_at REAL NOT NULL DEFAULT 0
            );
            CREATE INDEX IF NOT EXISTS idx_uloc_sys ON universe_locations(star_system, parent_body, kind);
            CREATE TABLE IF NOT EXISTS universe_vehicles (
                vehicle_key TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                manufacturer TEXT NOT NULL DEFAULT '',
                role TEXT NOT NULL DEFAULT '',
                size_class TEXT NOT NULL DEFAULT 'Small',
                pad_size_num INTEGER NOT NULL DEFAULT 2,
                length_m REAL NOT NULL DEFAULT 0,
                beam_m REAL NOT NULL DEFAULT 0,
                height_m REAL NOT NULL DEFAULT 0,
                cargo_scu INTEGER NOT NULL DEFAULT 0,
                crew_min INTEGER NOT NULL DEFAULT 1,
                crew_max INTEGER NOT NULL DEFAULT 1,
                is_ground_vehicle INTEGER NOT NULL DEFAULT 0,
                production_status TEXT NOT NULL DEFAULT 'flight_ready',
                pledge_usd REAL NOT NULL DEFAULT 0,
                auec_price INTEGER NOT NULL DEFAULT 0,
                source TEXT NOT NULL DEFAULT 'builtin',
                updated_at REAL NOT NULL DEFAULT 0
            );
            CREATE INDEX IF NOT EXISTS idx_uveh_ground ON universe_vehicles(is_ground_vehicle, pad_size_num);
            ",
        )?;
        init_codex_schema_and_seed(&conn)?;

        // Backward-compatible additive migrations for existing Python aether_memory.db vaults.
        let mem_cols = table_columns(&conn, "memories");
        let legacy_memories = mem_cols.contains("occurred_at") || mem_cols.contains("learned_at");
        if !mem_cols.contains("embedding") {
            let _ = conn.execute("ALTER TABLE memories ADD COLUMN embedding BLOB", []);
        }
        if !mem_cols.contains("created_at") {
            let _ = conn.execute("ALTER TABLE memories ADD COLUMN created_at REAL NOT NULL DEFAULT 0.0", []);
            if mem_cols.contains("learned_at") && mem_cols.contains("occurred_at") {
                let _ = conn.execute(
                    "UPDATE memories SET created_at = COALESCE(learned_at, occurred_at, 0.0) WHERE created_at = 0.0",
                    [],
                );
            }
        }
        // Backfill missing 512d hash vectors on legacy Python memory rows.
        let missing_vecs: Vec<(String, String)> = conn
            .prepare("SELECT id, content FROM memories WHERE embedding IS NULL")
            .ok()
            .and_then(|mut s| {
                s.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
                    .ok()
                    .map(|rows| rows.filter_map(Result::ok).collect())
            })
            .unwrap_or_default();
        if !missing_vecs.is_empty() {
            if let Ok(mut upd) = conn.prepare("UPDATE memories SET embedding = ?1 WHERE id = ?2") {
                for (mid, content) in missing_vecs {
                    let blob = vec_to_blob(&embed_512d(&content));
                    let _ = upd.execute(params![blob, mid]);
                }
            }
        }

        let fts_cols = table_columns(&conn, "memories_fts");
        let legacy_memories_fts_has_skey = fts_cols.contains("semantic_key");
        let fts_active_cond = if mem_cols.contains("superseded_by") {
            "superseded_by IS NULL AND "
        } else {
            ""
        };
        if legacy_memories_fts_has_skey {
            let sql = format!(
                "INSERT INTO memories_fts (id, semantic_key, domain, content)
                 SELECT id, semantic_key, domain, content FROM memories
                 WHERE {fts_active_cond}id NOT IN (SELECT id FROM memories_fts)"
            );
            let _ = conn.execute(&sql, []);
        } else {
            let sql = format!(
                "INSERT INTO memories_fts (id, domain, content)
                 SELECT id, domain, content FROM memories
                 WHERE {fts_active_cond}id NOT IN (SELECT id FROM memories_fts)"
            );
            let _ = conn.execute(&sql, []);
        }

        let kos_cols = table_columns(&conn, "kos_dossier");
        let legacy_kos = kos_cols.contains("handle_key") && !kos_cols.contains("handle_lower");

        let ref_cols = table_columns(&conn, "refinery_jobs");
        let legacy_refinery = ref_cols.contains("started_at");
        if !ref_cols.contains("completed") {
            let _ = conn.execute("ALTER TABLE refinery_jobs ADD COLUMN completed INTEGER NOT NULL DEFAULT 0", []);
            if ref_cols.contains("notified") {
                let _ = conn.execute(
                    "UPDATE refinery_jobs SET completed = notified WHERE completed = 0 AND notified != 0",
                    [],
                );
            }
        }
        if !ref_cols.contains("created_at") {
            let _ = conn.execute("ALTER TABLE refinery_jobs ADD COLUMN created_at REAL NOT NULL DEFAULT 0.0", []);
            if ref_cols.contains("started_at") {
                let _ = conn.execute(
                    "UPDATE refinery_jobs SET created_at = started_at WHERE created_at = 0.0",
                    [],
                );
            }
        }

        let sec_cols = table_columns(&conn, "security_audit");
        let legacy_security_audit =
            sec_cols.contains("source") && sec_cols.contains("reasons_json") && sec_cols.contains("snippet");
        if !sec_cols.contains("event_type") {
            let _ = conn.execute("ALTER TABLE security_audit ADD COLUMN event_type TEXT NOT NULL DEFAULT ''", []);
            if sec_cols.contains("source") {
                let _ = conn.execute(
                    "UPDATE security_audit SET event_type = COALESCE(source, '') WHERE event_type = ''",
                    [],
                );
            }
        }
        if !sec_cols.contains("detail") {
            let _ = conn.execute("ALTER TABLE security_audit ADD COLUMN detail TEXT NOT NULL DEFAULT ''", []);
            if sec_cols.contains("snippet") {
                let _ = conn.execute(
                    "UPDATE security_audit SET detail = COALESCE(snippet, '') WHERE detail = ''",
                    [],
                );
            }
        }

        Ok(Self {
            conn: Mutex::new(conn),
            legacy_memories,
            legacy_memories_fts_has_skey,
            legacy_kos,
            legacy_refinery,
            legacy_security_audit,
        })
    }

    pub fn codex_count(&self) -> usize {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        count_codex(&conn)
    }

    pub fn query_codex(&self, q: Option<&str>, limit: usize) -> Vec<CodexEntry> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        match q {
            Some(s) if !s.trim().is_empty() => search_codex(&conn, s, limit),
            _ => list_codex(&conn, limit),
        }
    }

    pub fn test_codex_immutability_guard(&self) -> (bool, bool) {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let upd_blocked = conn
            .execute("UPDATE sc_codex SET content = 'tampered' WHERE id = 'codex_stanton_overview'", [])
            .is_err();
        let del_blocked = conn
            .execute("DELETE FROM sc_codex WHERE id = 'codex_stanton_overview'", [])
            .is_err();
        (upd_blocked, del_blocked)
    }

    pub fn add_memory(
        &self,
        content: &str,
        domain: &str,
        truth_class: &str,
        provenance: &str,
        scope: &str,
        semantic_key: Option<&str>,
        confidence: f64,
    ) -> MemoryRecord {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let id = format!("mem_{}", &Uuid::new_v4().simple().to_string()[..12]);
        let skey = semantic_key
            .map(str::to_string)
            .unwrap_or_else(|| format!("auto.{}", Uuid::new_v4().simple()));
        let ts = now_epoch();
        let vec_blob = vec_to_blob(&embed_512d(content));

        // Upsert by semantic_key cleanly (supports multi-row legacy DBs cleanly too)
        if let Ok(mut stmt) = conn.prepare("SELECT id FROM memories WHERE semantic_key = ?1") {
            if let Ok(old_ids) = stmt
                .query_map(params![skey], |r| r.get::<_, String>(0))
                .map(|rows| rows.filter_map(Result::ok).collect::<Vec<_>>())
            {
                for old_id in old_ids {
                    let _ = conn.execute("DELETE FROM memories_fts WHERE id = ?1", params![old_id]);
                }
            }
        }
        let _ = conn.execute("DELETE FROM memories WHERE semantic_key = ?1", params![skey]);

        if self.legacy_memories {
            let _ = conn.execute(
                "INSERT INTO memories (id, semantic_key, domain, truth_class, provenance, scope, content, confidence, occurred_at, learned_at, embedding, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9, ?10, ?9)",
                params![id, skey, domain, truth_class, provenance, scope, content, confidence, ts, vec_blob],
            );
        } else {
            let _ = conn.execute(
                "INSERT INTO memories (id, semantic_key, domain, truth_class, provenance, scope, content, confidence, embedding, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![id, skey, domain, truth_class, provenance, scope, content, confidence, vec_blob, ts],
            );
        }
        if self.legacy_memories_fts_has_skey {
            let _ = conn.execute(
                "INSERT INTO memories_fts (id, semantic_key, domain, content) VALUES (?1, ?2, ?3, ?4)",
                params![id, skey, domain, content],
            );
        } else {
            let _ = conn.execute(
                "INSERT INTO memories_fts (id, domain, content) VALUES (?1, ?2, ?3)",
                params![id, domain, content],
            );
        }
        MemoryRecord {
            id,
            semantic_key: skey,
            domain: domain.to_string(),
            truth_class: truth_class.to_string(),
            provenance: provenance.to_string(),
            scope: scope.to_string(),
            content: content.to_string(),
            confidence,
            created_at: ts,
            bm25_rank: None,
            vector_score: 0.0,
            rrf_score: 0.0,
        }
    }

    pub fn list_memories(&self, limit: usize, domain: Option<&str>) -> Vec<MemoryRecord> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let mut out = Vec::new();
        let active_filter = if self.legacy_memories { "superseded_by IS NULL" } else { "1=1" };
        if let Some(d) = domain {
            let sql = format!(
                "SELECT id, semantic_key, domain, truth_class, provenance, scope, content, confidence, created_at
                 FROM memories WHERE {active_filter} AND domain = ?1 ORDER BY created_at DESC LIMIT ?2"
            );
            if let Ok(mut stmt) = conn.prepare(&sql) {
                if let Ok(rows) = stmt.query_map(params![d, limit as i64], |r| {
                    Ok(MemoryRecord {
                        id: r.get(0)?,
                        semantic_key: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                        domain: r.get(2)?,
                        truth_class: r.get(3)?,
                        provenance: r.get(4)?,
                        scope: r.get(5)?,
                        content: r.get(6)?,
                        confidence: r.get(7)?,
                        created_at: r.get(8)?,
                        bm25_rank: None,
                        vector_score: 0.0,
                        rrf_score: 0.0,
                    })
                }) {
                    out.extend(rows.filter_map(Result::ok));
                }
            }
        } else {
            let sql = format!(
                "SELECT id, semantic_key, domain, truth_class, provenance, scope, content, confidence, created_at
                 FROM memories WHERE {active_filter} ORDER BY created_at DESC LIMIT ?1"
            );
            if let Ok(mut stmt) = conn.prepare(&sql) {
                if let Ok(rows) = stmt.query_map(params![limit as i64], |r| {
                    Ok(MemoryRecord {
                        id: r.get(0)?,
                        semantic_key: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                        domain: r.get(2)?,
                        truth_class: r.get(3)?,
                        provenance: r.get(4)?,
                        scope: r.get(5)?,
                        content: r.get(6)?,
                        confidence: r.get(7)?,
                        created_at: r.get(8)?,
                        bm25_rank: None,
                        vector_score: 0.0,
                        rrf_score: 0.0,
                    })
                }) {
                    out.extend(rows.filter_map(Result::ok));
                }
            }
        }
        out
    }

    pub fn hybrid_search(&self, query: &str, top_k: usize, scope_filter: Option<&str>) -> Vec<MemoryRecord> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let q_vec = embed_512d(query);
        let tokens: Vec<String> = query
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| w.len() >= 2)
            .map(|w| format!("\"{}\"*", w.to_lowercase()))
            .take(10)
            .collect();

        let mut bm25_ranks: HashMap<String, usize> = HashMap::new();
        if !tokens.is_empty() {
            let fts_q = tokens.join(" OR ");
            if let Ok(mut stmt) = conn.prepare(
                "SELECT id FROM memories_fts WHERE memories_fts MATCH ?1 ORDER BY bm25(memories_fts) ASC LIMIT 60",
            ) {
                if let Ok(rows) = stmt.query_map(params![fts_q], |r| r.get::<_, String>(0)) {
                    for (rank, id) in rows.filter_map(Result::ok).enumerate() {
                        bm25_ranks.insert(id, rank + 1);
                    }
                }
            }
        }

        let mut all_recs: Vec<(MemoryRecord, f32)> = Vec::new();
        let active_filter = if self.legacy_memories { "WHERE superseded_by IS NULL" } else { "" };
        let mem_sql = format!(
            "SELECT id, semantic_key, domain, truth_class, provenance, scope, content, confidence, embedding, created_at
             FROM memories {active_filter} ORDER BY created_at DESC LIMIT 1000"
        );
        if let Ok(mut stmt) = conn.prepare(&mem_sql) {
            if let Ok(rows) = stmt.query_map([], |r| {
                let blob: Option<Vec<u8>> = r.get(8)?;
                let rec = MemoryRecord {
                    id: r.get(0)?,
                    semantic_key: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                    domain: r.get(2)?,
                    truth_class: r.get(3)?,
                    provenance: r.get(4)?,
                    scope: r.get(5)?,
                    content: r.get(6)?,
                    confidence: r.get(7)?,
                    created_at: r.get(9)?,
                    bm25_rank: None,
                    vector_score: 0.0,
                    rrf_score: 0.0,
                };
                Ok((rec, blob))
            }) {
                for (mut rec, blob) in rows.filter_map(Result::ok) {
                    if let Some(sf) = scope_filter {
                        if rec.scope != sf {
                            continue;
                        }
                    }
                    let vscore = blob
                        .as_deref()
                        .map(|b| cosine(&q_vec, &blob_to_vec(b)))
                        .unwrap_or(0.0);
                    rec.vector_score = vscore;
                    all_recs.push((rec, vscore));
                }
            }
        }

        all_recs.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        let mut vec_ranks: HashMap<String, usize> = HashMap::new();
        for (i, (rec, score)) in all_recs.iter().enumerate() {
            if *score > 0.08 {
                vec_ranks.insert(rec.id.clone(), i + 1);
            }
        }

        let mut scored: Vec<MemoryRecord> = Vec::new();
        for (mut rec, vscore) in all_recs {
            let b_rank = bm25_ranks.get(&rec.id).copied();
            let v_rank = vec_ranks.get(&rec.id).copied();
            if b_rank.is_none() && v_rank.is_none() {
                continue;
            }
            let rrf_b = b_rank.map(|r| 1.0 / (60.0 + r as f64)).unwrap_or(0.0);
            let rrf_v = v_rank.map(|r| 1.0 / (60.0 + r as f64)).unwrap_or(0.0);
            let total = rrf_b + rrf_v;
            if total < 0.012 && vscore < 0.22 {
                continue;
            }
            rec.bm25_rank = b_rank;
            rec.rrf_score = total;
            scored.push(rec);
        }

        scored.sort_by(|a, b| b.rrf_score.partial_cmp(&a.rrf_score).unwrap_or(std::cmp::Ordering::Equal));
        scored.truncate(top_k);
        scored
    }

    pub fn sync_api_reference_doc(&self, doc_path: &Path) -> usize {
        let Ok(md) = std::fs::read_to_string(doc_path) else {
            return 0;
        };
        self.sync_api_reference_markdown(&md)
    }

    pub fn sync_api_reference_markdown(&self, md: &str) -> usize {
        let sections = parse_markdown_api_sections(md);
        for (idx, sec) in sections.iter().enumerate() {
            let body = format!(
                "{}\n{}",
                sec["heading"].as_str().unwrap_or(""),
                sec["body"].as_str().unwrap_or("")
            );
            self.add_memory(
                &body,
                "api_canon",
                "lore_canon",
                "docs/STAR_CITIZEN_AND_AETHER_API.md",
                "public",
                Some(&format!("api_canon.sec_{idx}")),
                1.0,
            );
        }
        sections.len()
    }

    pub fn log_security_event(&self, event_type: &str, detail: &str) {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let id = format!("sec_{}", &Uuid::new_v4().simple().to_string()[..10]);
        let ts = now_epoch();
        if self.legacy_security_audit {
            let _ = conn.execute(
                "INSERT INTO security_audit (id, source, reasons_json, snippet, event_type, detail, created_at)
                 VALUES (?1, ?2, '[]', ?3, ?2, ?3, ?4)",
                params![id, event_type, detail, ts],
            );
        } else {
            let _ = conn.execute(
                "INSERT INTO security_audit (id, event_type, detail, created_at) VALUES (?1, ?2, ?3, ?4)",
                params![id, event_type, detail, ts],
            );
        }
    }

    pub fn record_friend_incident(
        &self,
        friend_name: &str,
        ship_name: &str,
        incident_type: &str,
        zone: &str,
        summary: &str,
        occurred_at_override: Option<f64>,
    ) -> String {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let id = format!("inc_{}", &Uuid::new_v4().simple().to_string()[..10]);
        let ts = occurred_at_override.unwrap_or_else(now_epoch);
        let _ = conn.execute(
            "INSERT INTO friend_incidents (id, friend_name, ship_name, incident_type, zone, summary, occurred_at, followed_up)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0)",
            params![id, friend_name, ship_name, incident_type, zone, summary, ts],
        );
        id
    }

    pub fn pop_due_friend_followups(&self, delay_sec: f64) -> Vec<Value> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let cutoff = now_epoch() - delay_sec;
        let Ok(mut stmt) = conn.prepare(
            "SELECT id, friend_name, ship_name, incident_type, zone, summary, occurred_at
             FROM friend_incidents
             WHERE followed_up = 0 AND occurred_at <= ?1
             ORDER BY occurred_at ASC LIMIT 5",
        ) else {
            return Vec::new();
        };
        let due: Vec<Value> = stmt
            .query_map(params![cutoff], |r| {
                Ok(json!({
                    "id": r.get::<_, String>(0)?,
                    "friend_name": r.get::<_, String>(1)?,
                    "ship_name": r.get::<_, String>(2)?,
                    "incident_type": r.get::<_, String>(3)?,
                    "zone": r.get::<_, String>(4)?,
                    "summary": r.get::<_, String>(5)?,
                    "occurred_at": r.get::<_, f64>(6)?,
                }))
            })
            .map(|rows| rows.filter_map(Result::ok).collect())
            .unwrap_or_default();
        for item in &due {
            if let Some(id) = item["id"].as_str() {
                let _ = conn.execute(
                    "UPDATE friend_incidents SET followed_up = 1 WHERE id = ?1",
                    params![id],
                );
            }
        }
        due
    }

    pub fn list_recent_incidents(&self, limit: usize) -> Vec<Value> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let Ok(mut stmt) = conn.prepare(
            "SELECT id, friend_name, ship_name, incident_type, zone, summary, occurred_at, followed_up
             FROM friend_incidents ORDER BY occurred_at DESC LIMIT ?1",
        ) else {
            return Vec::new();
        };
        stmt.query_map(params![limit as i64], |r| {
            Ok(json!({
                "id": r.get::<_, String>(0)?,
                "friend_name": r.get::<_, String>(1)?,
                "ship_name": r.get::<_, String>(2)?,
                "incident_type": r.get::<_, String>(3)?,
                "zone": r.get::<_, String>(4)?,
                "summary": r.get::<_, String>(5)?,
                "occurred_at": r.get::<_, f64>(6)?,
                "followed_up": r.get::<_, i64>(7)? != 0,
            }))
        })
        .map(|rows| rows.filter_map(Result::ok).collect())
        .unwrap_or_default()
    }

    pub fn record_receipt(&self, action_id: &str, params_val: &Value, status: &str, reason: &str, source: &str) -> Value {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let id = format!("rcpt_{}", &Uuid::new_v4().simple().to_string()[..10]);
        let ts = now_epoch();
        let pjson = serde_json::to_string(params_val).unwrap_or_else(|_| "{}".to_string());
        let _ = conn.execute(
            "INSERT INTO action_receipts (id, action_id, parameters_json, status, reason, source, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![id, action_id, pjson, status, reason, source, ts],
        );
        json!({
            "id": id,
            "action_id": action_id,
            "parameters": params_val,
            "status": status,
            "reason": reason,
            "source": source,
            "created_at": ts,
        })
    }

    pub fn list_receipts(&self, limit: usize) -> Vec<Value> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let Ok(mut stmt) = conn.prepare(
            "SELECT id, action_id, parameters_json, status, reason, source, created_at
             FROM action_receipts ORDER BY created_at DESC LIMIT ?1",
        ) else {
            return Vec::new();
        };
        stmt.query_map(params![limit as i64], |r| {
            let pstr: String = r.get(2)?;
            let pval: Value = serde_json::from_str(&pstr).unwrap_or_else(|_| json!({}));
            Ok(json!({
                "id": r.get::<_, String>(0)?,
                "action_id": r.get::<_, String>(1)?,
                "parameters": pval,
                "status": r.get::<_, String>(3)?,
                "reason": r.get::<_, String>(4)?,
                "source": r.get::<_, String>(5)?,
                "created_at": r.get::<_, f64>(6)?,
            }))
        })
        .map(|rows| rows.filter_map(Result::ok).collect())
        .unwrap_or_default()
    }

    pub fn list_security_audit(&self, limit: usize) -> Vec<Value> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let Ok(mut stmt) = conn.prepare(
            "SELECT id, event_type, detail, created_at FROM security_audit ORDER BY created_at DESC LIMIT ?1",
        ) else {
            return Vec::new();
        };
        stmt.query_map(params![limit as i64], |r| {
            Ok(json!({
                "id": r.get::<_, String>(0)?,
                "event_type": r.get::<_, String>(1)?,
                "detail": r.get::<_, String>(2)?,
                "created_at": r.get::<_, f64>(3)?,
            }))
        })
        .map(|rows| rows.filter_map(Result::ok).collect())
        .unwrap_or_default()
    }

    pub fn upsert_kos_entry(
        &self,
        handle: &str,
        reason: &str,
        threat_level: &str,
        last_ship: &str,
        last_zone: &str,
        added_by: &str,
    ) -> Result<Value, String> {
        let clean = handle.trim();
        if clean.len() < 2 {
            return Err("Handle must be at least 2 characters.".to_string());
        }
        let low = clean.to_lowercase();
        let ts = now_epoch();
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        if self.legacy_kos {
            let _ = conn.execute(
                "INSERT INTO kos_dossier (handle_key, handle, reason, threat_level, last_ship, last_zone, added_by, sightings_count, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1, ?8, ?8)
                 ON CONFLICT(handle_key) DO UPDATE SET
                   handle=excluded.handle, reason=excluded.reason, threat_level=excluded.threat_level,
                   last_ship=CASE WHEN excluded.last_ship != '' THEN excluded.last_ship ELSE kos_dossier.last_ship END,
                   last_zone=CASE WHEN excluded.last_zone != '' THEN excluded.last_zone ELSE kos_dossier.last_zone END,
                   sightings_count=kos_dossier.sightings_count + 1, updated_at=excluded.updated_at",
                params![low, clean, reason, threat_level.to_uppercase(), last_ship, last_zone, added_by, ts],
            );
        } else {
            let _ = conn.execute(
                "INSERT INTO kos_dossier (handle_lower, handle, reason, threat_level, last_ship, last_zone, added_by, sightings, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1, ?8)
                 ON CONFLICT(handle_lower) DO UPDATE SET
                   handle=excluded.handle, reason=excluded.reason, threat_level=excluded.threat_level,
                   last_ship=CASE WHEN excluded.last_ship != '' THEN excluded.last_ship ELSE kos_dossier.last_ship END,
                   last_zone=CASE WHEN excluded.last_zone != '' THEN excluded.last_zone ELSE kos_dossier.last_zone END,
                   sightings=kos_dossier.sightings + 1, updated_at=excluded.updated_at",
                params![low, clean, reason, threat_level.to_uppercase(), last_ship, last_zone, added_by, ts],
            );
        }
        Ok(json!({
            "handle": clean,
            "reason": reason,
            "threat_level": threat_level.to_uppercase(),
            "last_ship": last_ship,
            "last_zone": last_zone,
            "added_by": added_by,
            "updated_at": ts,
        }))
    }

    pub fn check_kos_handle(&self, handle: &str) -> Option<Value> {
        let low = handle.trim().to_lowercase();
        if low.is_empty() {
            return None;
        }
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let sql = if self.legacy_kos {
            "SELECT handle, reason, threat_level, last_ship, last_zone, sightings_count, updated_at
             FROM kos_dossier WHERE handle_key = ?1"
        } else {
            "SELECT handle, reason, threat_level, last_ship, last_zone, sightings, updated_at
             FROM kos_dossier WHERE handle_lower = ?1"
        };
        conn.query_row(sql, params![low], |r| {
            Ok(json!({
                "handle": r.get::<_, String>(0)?,
                "reason": r.get::<_, String>(1)?,
                "threat_level": r.get::<_, String>(2)?,
                "last_ship": r.get::<_, String>(3)?,
                "last_zone": r.get::<_, String>(4)?,
                "sightings": r.get::<_, i64>(5)?,
                "updated_at": r.get::<_, f64>(6)?,
            }))
        })
        .ok()
    }

    pub fn list_kos_dossier(&self, limit: usize) -> Vec<Value> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let sql = if self.legacy_kos {
            "SELECT handle, reason, threat_level, last_ship, last_zone, added_by, sightings_count, updated_at
             FROM kos_dossier ORDER BY updated_at DESC LIMIT ?1"
        } else {
            "SELECT handle, reason, threat_level, last_ship, last_zone, added_by, sightings, updated_at
             FROM kos_dossier ORDER BY updated_at DESC LIMIT ?1"
        };
        let Ok(mut stmt) = conn.prepare(sql) else {
            return Vec::new();
        };
        stmt.query_map(params![limit as i64], |r| {
            Ok(json!({
                "handle": r.get::<_, String>(0)?,
                "reason": r.get::<_, String>(1)?,
                "threat_level": r.get::<_, String>(2)?,
                "last_ship": r.get::<_, String>(3)?,
                "last_zone": r.get::<_, String>(4)?,
                "added_by": r.get::<_, String>(5)?,
                "sightings": r.get::<_, i64>(6)?,
                "updated_at": r.get::<_, f64>(7)?,
            }))
        })
        .map(|rows| rows.filter_map(Result::ok).collect())
        .unwrap_or_default()
    }

    pub fn remove_kos_entry(&self, handle: &str) -> bool {
        let low = handle.trim().to_lowercase();
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let sql = if self.legacy_kos {
            "DELETE FROM kos_dossier WHERE handle_key = ?1"
        } else {
            "DELETE FROM kos_dossier WHERE handle_lower = ?1"
        };
        conn.execute(sql, params![low])
            .map(|n| n > 0)
            .unwrap_or(false)
    }

    pub fn add_pilot_log_entry(&self, category: &str, summary: &str, auec_delta: i64, scu: f64, location: &str) -> Value {
        let id = format!("log_{}", &Uuid::new_v4().simple().to_string()[..10]);
        let ts = now_epoch();
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let _ = conn.execute(
            "INSERT INTO pilot_logbook (id, category, summary, auec_delta, scu, location, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![id, category, summary, auec_delta, scu, location, ts],
        );
        json!({
            "id": id,
            "category": category,
            "summary": summary,
            "auec_delta": auec_delta,
            "scu": scu,
            "location": location,
            "created_at": ts,
        })
    }

    pub fn get_pilot_logbook_summary(&self, limit: usize) -> Value {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let mut entries = Vec::new();
        if let Ok(mut stmt) = conn.prepare(
            "SELECT id, category, summary, auec_delta, scu, location, created_at
             FROM pilot_logbook ORDER BY created_at DESC LIMIT ?1",
        ) {
            if let Ok(rows) = stmt.query_map(params![limit as i64], |r| {
                Ok(json!({
                    "id": r.get::<_, String>(0)?,
                    "category": r.get::<_, String>(1)?,
                    "summary": r.get::<_, String>(2)?,
                    "auec_delta": r.get::<_, i64>(3)?,
                    "scu": r.get::<_, f64>(4)?,
                    "location": r.get::<_, String>(5)?,
                    "created_at": r.get::<_, f64>(6)?,
                }))
            }) {
                entries.extend(rows.filter_map(Result::ok));
            }
        }
        let net_auec: i64 = conn
            .query_row("SELECT COALESCE(SUM(auec_delta), 0) FROM pilot_logbook", [], |r| r.get(0))
            .unwrap_or(0);
        let total_scu: f64 = conn
            .query_row("SELECT COALESCE(SUM(scu), 0) FROM pilot_logbook", [], |r| r.get(0))
            .unwrap_or(0.0);
        let total_entries: i64 = conn
            .query_row("SELECT COUNT(*) FROM pilot_logbook", [], |r| r.get(0))
            .unwrap_or(0);
        json!({
            "net_auec": net_auec,
            "total_scu": total_scu,
            "total_entries": total_entries,
            "entries": entries,
        })
    }

    pub fn add_refinery_job(&self, station: &str, ore_name: &str, method: &str, scu: f64, duration_minutes: f64) -> Value {
        let id = format!("ref_{}", &Uuid::new_v4().simple().to_string()[..10]);
        let ts = now_epoch();
        let ready_at = ts + (duration_minutes.max(0.0001) * 60.0);
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        if self.legacy_refinery {
            let _ = conn.execute(
                "INSERT INTO refinery_jobs (id, station, ore_name, method, scu, started_at, ready_at, notified, completed, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0, 0, ?6)",
                params![id, station, ore_name, method, scu, ts, ready_at],
            );
        } else {
            let _ = conn.execute(
                "INSERT INTO refinery_jobs (id, station, ore_name, method, scu, ready_at, completed, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, ?7)",
                params![id, station, ore_name, method, scu, ready_at, ts],
            );
        }
        json!({
            "id": id,
            "station": station,
            "ore_name": ore_name,
            "method": method,
            "scu": scu,
            "ready_at": ready_at,
            "ready": false,
        })
    }

    pub fn list_refinery_jobs(&self, include_completed: bool) -> Vec<Value> {
        let now = now_epoch();
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let sql = if include_completed {
            "SELECT id, station, ore_name, method, scu, ready_at, completed FROM refinery_jobs ORDER BY ready_at ASC"
        } else {
            "SELECT id, station, ore_name, method, scu, ready_at, completed FROM refinery_jobs WHERE completed = 0 ORDER BY ready_at ASC"
        };
        let Ok(mut stmt) = conn.prepare(sql) else {
            return Vec::new();
        };
        stmt.query_map([], |r| {
            let ready_at: f64 = r.get(5)?;
            let completed: i64 = r.get(6)?;
            let rem = (ready_at - now).max(0.0);
            let rem_sec = rem.round() as u64;
            let formatted = if completed != 0 || rem_sec == 0 {
                "READY".to_string()
            } else if rem_sec >= 3600 {
                let hrs = rem_sec / 3600;
                let mins = (rem_sec % 3600) / 60;
                format!("{hrs}h {mins:02}m")
            } else {
                let mins = rem_sec / 60;
                let secs = rem_sec % 60;
                format!("{mins:02}:{secs:02}")
            };
            Ok(json!({
                "id": r.get::<_, String>(0)?,
                "station": r.get::<_, String>(1)?,
                "ore_name": r.get::<_, String>(2)?,
                "method": r.get::<_, String>(3)?,
                "scu": r.get::<_, f64>(4)?,
                "ready_at": ready_at,
                "remaining_sec": rem_sec,
                "formatted": formatted,
                "ready": completed != 0 || rem <= 0.0,
            }))
        })
        .map(|rows| rows.filter_map(Result::ok).collect())
        .unwrap_or_default()
    }

    pub fn remove_refinery_job(&self, id_or_station: &str) -> usize {
        let key = id_or_station.trim();
        if key.is_empty() {
            return 0;
        }
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        if key.starts_with("ref_") {
            conn.execute("DELETE FROM refinery_jobs WHERE id = ?1", params![key])
                .unwrap_or(0)
        } else {
            conn.execute(
                "DELETE FROM refinery_jobs WHERE id = ?1 OR LOWER(station) = LOWER(?1)",
                params![key],
            )
            .unwrap_or(0)
        }
    }

    pub fn upsert_cached_components(&self, rows: &[(String, String, i64, String, String, String)]) {
        if rows.is_empty() {
            return;
        }
        let ts = now_epoch();
        let mut conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let Ok(tx) = conn.transaction() else {
            return;
        };
        if rows.len() > 60 {
            let _ = tx.execute("DELETE FROM sc_components_cache WHERE uuid LIKE 'seed-%'", []);
        }
        if let Ok(mut stmt) = tx.prepare(
            "INSERT INTO sc_components_cache (uuid, category, size, sub_type, name, json_data, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(uuid) DO UPDATE SET
               category = excluded.category,
               size = excluded.size,
               sub_type = excluded.sub_type,
               name = excluded.name,
               json_data = excluded.json_data,
               updated_at = excluded.updated_at",
        ) {
            for (uuid, category, size, sub_type, name, json_data) in rows {
                let _ = stmt.execute(params![uuid, category, size, sub_type, name, json_data, ts]);
            }
        }
        let _ = tx.commit();
    }

    pub fn load_cached_components(&self) -> (Vec<String>, f64) {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let newest: f64 = conn
            .query_row("SELECT COALESCE(MAX(updated_at), 0.0) FROM sc_components_cache", [], |r| r.get(0))
            .unwrap_or(0.0);
        let Ok(mut stmt) = conn.prepare("SELECT json_data FROM sc_components_cache") else {
            return (Vec::new(), 0.0);
        };
        let list = stmt
            .query_map([], |r| r.get::<_, String>(0))
            .map(|rows| rows.filter_map(Result::ok).collect())
            .unwrap_or_default();
        (list, newest)
    }

    pub fn upsert_cached_ship(&self, slug: &str, name: &str, class_name: &str, json_data: &str) {
        let ts = now_epoch();
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let _ = conn.execute(
            "INSERT INTO sc_ships_cache (slug, name, class_name, json_data, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(slug) DO UPDATE SET
               name = excluded.name,
               class_name = excluded.class_name,
               json_data = excluded.json_data,
               updated_at = excluded.updated_at",
            params![slug, name, class_name, json_data, ts],
        );
    }

    pub fn load_cached_ship(&self, query: &str) -> Option<(String, f64)> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return None;
        }
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.query_row(
            "SELECT json_data, updated_at FROM sc_ships_cache
             WHERE lower(slug) = ?1 OR lower(class_name) = ?1 OR lower(name) = ?1
             ORDER BY CASE WHEN lower(slug) LIKE '%-bis%' OR lower(slug) LIKE '%-exec%' OR lower(slug) LIKE '%-wikelo%' OR lower(slug) LIKE '%-collector%' THEN 1 ELSE 0 END,
                      length(slug) ASC, updated_at DESC LIMIT 1",
            params![q],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, f64>(1)?)),
        )
        .ok()
    }

    pub fn list_cached_ships(&self) -> Vec<(String, String, String)> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let Ok(mut stmt) = conn.prepare("SELECT slug, name, class_name FROM sc_ships_cache ORDER BY name ASC") else {
            return Vec::new();
        };
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .map(|rows| rows.filter_map(Result::ok).collect())
            .unwrap_or_default()
    }

    pub fn set_custom_loadout_slot(&self, ship_slug: &str, group_id: &str, item_uuid: &str, item_json: &str) {
        let ts = now_epoch();
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let _ = conn.execute(
            "INSERT INTO ship_custom_loadout (ship_slug, group_id, item_uuid, item_json, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(ship_slug, group_id) DO UPDATE SET
               item_uuid = excluded.item_uuid,
               item_json = excluded.item_json,
               updated_at = excluded.updated_at",
            params![ship_slug, group_id, item_uuid, item_json, ts],
        );
    }

    pub fn reset_custom_loadout(&self, ship_slug: &str, group_id: Option<&str>) {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(gid) = group_id.filter(|s| !s.trim().is_empty()) {
            let _ = conn.execute(
                "DELETE FROM ship_custom_loadout WHERE ship_slug = ?1 AND group_id = ?2",
                params![ship_slug, gid],
            );
        } else {
            let _ = conn.execute(
                "DELETE FROM ship_custom_loadout WHERE ship_slug = ?1",
                params![ship_slug],
            );
        }
    }

    pub fn get_custom_loadout(&self, ship_slug: &str) -> HashMap<String, String> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let mut out = HashMap::new();
        let Ok(mut stmt) = conn.prepare(
            "SELECT group_id, item_json FROM ship_custom_loadout WHERE ship_slug = ?1",
        ) else {
            return out;
        };
        if let Ok(rows) = stmt.query_map(params![ship_slug], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))) {
            for (k, v) in rows.filter_map(Result::ok) {
                out.insert(k, v);
            }
        }
        out
    }

    #[allow(clippy::too_many_arguments)]
    pub fn add_shopping_item(
        &self,
        ship_slug: &str,
        ship_name: &str,
        slot_group: &str,
        item_uuid: &str,
        item_name: &str,
        category: &str,
        sub_type: &str,
        size: i64,
        quantity: i64,
        unit_price_auec: i64,
        planet: &str,
        shop_name: &str,
        notes: &str,
        remind_on_arrival: bool,
        remind_at_epoch: Option<f64>,
    ) -> Value {
        let ts = now_epoch();
        let qty = quantity.max(1);
        let roa = if remind_on_arrival { 1 } else { 0 };
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());

        // Replace/merge an existing unpurchased entry for the same ship + slot + item
        let existing_id: Option<String> = conn
            .query_row(
                "SELECT id FROM ship_shopping_list
                 WHERE purchased = 0 AND ship_slug = ?1 AND slot_group = ?2 AND lower(item_name) = lower(?3)
                 LIMIT 1",
                params![ship_slug, slot_group, item_name],
                |r| r.get(0),
            )
            .ok();

        let id = if let Some(eid) = existing_id {
            let _ = conn.execute(
                "UPDATE ship_shopping_list SET
                   quantity = ?1, unit_price_auec = ?2, planet = ?3, shop_name = ?4,
                   notes = ?5, remind_on_arrival = ?6, remind_at_epoch = COALESCE(?7, remind_at_epoch)
                 WHERE id = ?8",
                params![qty, unit_price_auec, planet, shop_name, notes, roa, remind_at_epoch, eid],
            );
            eid
        } else {
            let nid = format!("shop_{}", &Uuid::new_v4().simple().to_string()[..10]);
            let _ = conn.execute(
                "INSERT INTO ship_shopping_list
                 (id, ship_slug, ship_name, slot_group, item_uuid, item_name, category, sub_type,
                  size, quantity, unit_price_auec, planet, shop_name, notes, remind_on_arrival,
                  remind_at_epoch, purchased, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, 0, ?17)",
                params![
                    nid,
                    ship_slug,
                    ship_name,
                    slot_group,
                    item_uuid,
                    item_name,
                    category,
                    sub_type,
                    size,
                    qty,
                    unit_price_auec,
                    planet,
                    shop_name,
                    notes,
                    roa,
                    remind_at_epoch,
                    ts
                ],
            );
            nid
        };

        json!({
            "id": id,
            "ship_slug": ship_slug,
            "ship_name": ship_name,
            "slot_group": slot_group,
            "item_uuid": item_uuid,
            "item_name": item_name,
            "category": category,
            "sub_type": sub_type,
            "size": size,
            "quantity": qty,
            "unit_price_auec": unit_price_auec,
            "total_price_auec": unit_price_auec * qty,
            "planet": planet,
            "shop_name": shop_name,
            "notes": notes,
            "remind_on_arrival": remind_on_arrival,
            "remind_at_epoch": remind_at_epoch,
            "purchased": false,
            "created_at": ts,
        })
    }

    pub fn list_shopping_items(&self, include_purchased: bool) -> Vec<Value> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let sql = if include_purchased {
            "SELECT id, ship_slug, ship_name, slot_group, item_uuid, item_name, category, sub_type,
                    size, quantity, unit_price_auec, planet, shop_name, notes, remind_on_arrival,
                    remind_at_epoch, purchased, created_at
             FROM ship_shopping_list ORDER BY purchased ASC, planet ASC, created_at DESC"
        } else {
            "SELECT id, ship_slug, ship_name, slot_group, item_uuid, item_name, category, sub_type,
                    size, quantity, unit_price_auec, planet, shop_name, notes, remind_on_arrival,
                    remind_at_epoch, purchased, created_at
             FROM ship_shopping_list WHERE purchased = 0 ORDER BY planet ASC, created_at DESC"
        };
        let Ok(mut stmt) = conn.prepare(sql) else {
            return Vec::new();
        };
        stmt.query_map([], |r| {
            let qty: i64 = r.get(9)?;
            let price: i64 = r.get(10)?;
            Ok(json!({
                "id": r.get::<_, String>(0)?,
                "ship_slug": r.get::<_, String>(1)?,
                "ship_name": r.get::<_, String>(2)?,
                "slot_group": r.get::<_, String>(3)?,
                "item_uuid": r.get::<_, String>(4)?,
                "item_name": r.get::<_, String>(5)?,
                "category": r.get::<_, String>(6)?,
                "sub_type": r.get::<_, String>(7)?,
                "size": r.get::<_, i64>(8)?,
                "quantity": qty,
                "unit_price_auec": price,
                "total_price_auec": price * qty,
                "planet": r.get::<_, String>(11)?,
                "shop_name": r.get::<_, String>(12)?,
                "notes": r.get::<_, String>(13)?,
                "remind_on_arrival": r.get::<_, i64>(14)? != 0,
                "remind_at_epoch": r.get::<_, Option<f64>>(15)?,
                "purchased": r.get::<_, i64>(16)? != 0,
                "created_at": r.get::<_, f64>(17)?,
            }))
        })
        .map(|rows| rows.filter_map(Result::ok).collect())
        .unwrap_or_default()
    }

    pub fn toggle_shopping_item(&self, id_or_name: &str, purchased: Option<bool>) -> Option<Value> {
        let q = id_or_name.trim().to_lowercase();
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let row: Option<(String, i64)> = conn
            .query_row(
                "SELECT id, purchased FROM ship_shopping_list
                 WHERE lower(id) = ?1 OR lower(item_name) LIKE ?2 LIMIT 1",
                params![q, format!("%{q}%")],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .ok();
        let (target_id, cur_p) = row?;
        let next_p = purchased.map(|b| if b { 1 } else { 0 }).unwrap_or(if cur_p != 0 { 0 } else { 1 });
        let _ = conn.execute(
            "UPDATE ship_shopping_list SET purchased = ?1 WHERE id = ?2",
            params![next_p, target_id],
        );
        drop(conn);
        self.list_shopping_items(true)
            .into_iter()
            .find(|v| v["id"].as_str() == Some(target_id.as_str()))
    }

    pub fn remove_shopping_item(&self, id_or_name: &str) -> bool {
        let q = id_or_name.trim().to_lowercase();
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let n = conn
            .execute(
                "DELETE FROM ship_shopping_list WHERE lower(id) = ?1 OR lower(item_name) LIKE ?2",
                params![q, format!("%{q}%")],
            )
            .unwrap_or(0);
        n > 0
    }

    pub fn clear_shopping_list(&self, only_purchased: bool) -> usize {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        if only_purchased {
            conn.execute("DELETE FROM ship_shopping_list WHERE purchased = 1", []).unwrap_or(0)
        } else {
            conn.execute("DELETE FROM ship_shopping_list", []).unwrap_or(0)
        }
    }

    pub fn arm_shopping_reminder(
        &self,
        id_or_name: Option<&str>,
        planet: Option<&str>,
        remind_on_arrival: Option<bool>,
        remind_at_epoch: Option<f64>,
    ) -> usize {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let roa_sql = remind_on_arrival.map(|b| if b { 1 } else { 0 });
        if let Some(q) = id_or_name.map(str::trim).filter(|s| !s.is_empty()) {
            let low = q.to_lowercase();
            conn.execute(
                "UPDATE ship_shopping_list SET
                   remind_on_arrival = COALESCE(?1, remind_on_arrival),
                   remind_at_epoch = COALESCE(?2, remind_at_epoch)
                 WHERE purchased = 0 AND (lower(id) = ?3 OR lower(item_name) LIKE ?4)",
                params![roa_sql, remind_at_epoch, low, format!("%{low}%")],
            )
            .unwrap_or(0)
        } else if let Some(pl) = planet.map(str::trim).filter(|s| !s.is_empty()) {
            conn.execute(
                "UPDATE ship_shopping_list SET
                   remind_on_arrival = COALESCE(?1, remind_on_arrival),
                   remind_at_epoch = COALESCE(?2, remind_at_epoch)
                 WHERE purchased = 0 AND lower(planet) LIKE ?3",
                params![roa_sql, remind_at_epoch, format!("%{}%", pl.to_lowercase())],
            )
            .unwrap_or(0)
        } else {
            conn.execute(
                "UPDATE ship_shopping_list SET
                   remind_on_arrival = COALESCE(?1, remind_on_arrival),
                   remind_at_epoch = COALESCE(?2, remind_at_epoch)
                 WHERE purchased = 0",
                params![roa_sql, remind_at_epoch],
            )
            .unwrap_or(0)
        }
    }

    pub fn pop_due_shopping_time_reminders(&self) -> Vec<Value> {
        let now = now_epoch();
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let mut due = Vec::new();
        if let Ok(mut stmt) = conn.prepare(
            "SELECT id, item_name, quantity, planet, shop_name, unit_price_auec, ship_name
             FROM ship_shopping_list
             WHERE purchased = 0 AND remind_at_epoch IS NOT NULL AND remind_at_epoch <= ?1",
        ) {
            if let Ok(rows) = stmt.query_map(params![now], |r| {
                let qty: i64 = r.get(2)?;
                let price: i64 = r.get(5)?;
                Ok(json!({
                    "id": r.get::<_, String>(0)?,
                    "item_name": r.get::<_, String>(1)?,
                    "quantity": qty,
                    "planet": r.get::<_, String>(3)?,
                    "shop_name": r.get::<_, String>(4)?,
                    "total_price_auec": qty * price,
                    "ship_name": r.get::<_, String>(6)?,
                }))
            }) {
                due.extend(rows.filter_map(Result::ok));
            }
        }
        if !due.is_empty() {
            let _ = conn.execute(
                "UPDATE ship_shopping_list SET remind_at_epoch = NULL
                 WHERE remind_at_epoch IS NOT NULL AND remind_at_epoch <= ?1",
                params![now],
            );
        }
        due
    }

    pub fn upsert_vehicle_index(&self, rows: &[(String, String, String, String, String, i64)]) {
        if rows.is_empty() {
            return;
        }
        let ts = now_epoch();
        let mut conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let Ok(tx) = conn.transaction() else {
            return;
        };
        if let Ok(mut stmt) = tx.prepare(
            "INSERT INTO sc_vehicle_index (slug, name, class_name, manufacturer, role, size_class, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(slug) DO UPDATE SET
               name = excluded.name,
               class_name = excluded.class_name,
               manufacturer = excluded.manufacturer,
               role = excluded.role,
               size_class = excluded.size_class,
               updated_at = excluded.updated_at",
        ) {
            for (slug, name, class_name, mfg, role, sz) in rows {
                let _ = stmt.execute(params![slug, name, class_name, mfg, role, sz, ts]);
            }
        }
        let _ = tx.commit();
    }

    pub fn list_vehicle_index(&self) -> (Vec<Value>, f64) {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let newest: f64 = conn
            .query_row("SELECT COALESCE(MAX(updated_at), 0.0) FROM sc_vehicle_index", [], |r| r.get(0))
            .unwrap_or(0.0);
        let Ok(mut stmt) = conn.prepare(
            "SELECT slug, name, class_name, manufacturer, role, size_class FROM sc_vehicle_index ORDER BY name ASC",
        ) else {
            return (Vec::new(), 0.0);
        };
        let list = stmt
            .query_map([], |r| {
                Ok(json!({
                    "slug": r.get::<_, String>(0)?,
                    "name": r.get::<_, String>(1)?,
                    "class_name": r.get::<_, String>(2)?,
                    "manufacturer": r.get::<_, String>(3)?,
                    "role": r.get::<_, String>(4)?,
                    "size_class": r.get::<_, i64>(5)?,
                }))
            })
            .map(|rows| rows.filter_map(Result::ok).collect())
            .unwrap_or_default();
        (list, newest)
    }

    pub fn set_installed_profile_slot(
        &self,
        ship_slug: &str,
        ship_name: &str,
        group_id: &str,
        item_uuid: &str,
        item_json: &str,
    ) {
        let ts = now_epoch();
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let _ = conn.execute(
            "INSERT INTO ship_installed_profile (ship_slug, ship_name, group_id, item_uuid, item_json, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(ship_slug, group_id) DO UPDATE SET
               ship_name = excluded.ship_name,
               item_uuid = excluded.item_uuid,
               item_json = excluded.item_json,
               updated_at = excluded.updated_at",
            params![ship_slug, ship_name, group_id, item_uuid, item_json, ts],
        );
        // Remove any planned preview on the exact same slot so planned doesn't shadow installed
        let _ = conn.execute(
            "DELETE FROM ship_custom_loadout WHERE ship_slug = ?1 AND group_id = ?2",
            params![ship_slug, group_id],
        );
        // Ensure fitted ship exists in the interactive hangar roster (without clobbering status)
        let _ = conn.execute(
            "INSERT INTO user_hangar_ships
             (ship_slug, ship_name, status, claimed, added_at, updated_at)
             VALUES (?1, ?2, 'STORED', 1, ?3, ?3)
             ON CONFLICT(ship_slug) DO UPDATE SET
               ship_name = excluded.ship_name,
               updated_at = excluded.updated_at",
            params![ship_slug, ship_name, ts],
        );
    }

    pub fn reset_installed_profile(&self, ship_slug: &str, group_id: Option<&str>) {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(gid) = group_id.filter(|s| !s.trim().is_empty()) {
            let _ = conn.execute(
                "DELETE FROM ship_installed_profile WHERE ship_slug = ?1 AND group_id = ?2",
                params![ship_slug, gid],
            );
        } else {
            let _ = conn.execute(
                "DELETE FROM ship_installed_profile WHERE ship_slug = ?1",
                params![ship_slug],
            );
        }
    }

    pub fn get_installed_profile(&self, ship_slug: &str) -> HashMap<String, String> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let mut out = HashMap::new();
        let Ok(mut stmt) = conn.prepare(
            "SELECT group_id, item_json FROM ship_installed_profile WHERE ship_slug = ?1",
        ) else {
            return out;
        };
        if let Ok(rows) = stmt.query_map(params![ship_slug], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))) {
            for (k, v) in rows.filter_map(Result::ok) {
                out.insert(k, v);
            }
        }
        out
    }

    pub fn list_saved_ship_profiles(&self) -> Vec<Value> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let Ok(mut stmt) = conn.prepare(
            "SELECT ship_slug, MAX(ship_name), COUNT(*), MAX(updated_at)
             FROM ship_installed_profile
             GROUP BY ship_slug
             ORDER BY MAX(updated_at) DESC",
        ) else {
            return Vec::new();
        };
        stmt.query_map([], |r| {
            let cnt: i64 = r.get(2)?;
            Ok(json!({
                "ship_slug": r.get::<_, String>(0)?,
                "ship_name": r.get::<_, String>(1)?,
                "custom_slots": cnt,
                "slots_modified": cnt,
                "updated_at": r.get::<_, f64>(3)?,
            }))
        })
        .map(|rows| rows.filter_map(Result::ok).collect())
        .unwrap_or_default()
    }

    pub fn commit_planned_to_installed(&self, ship_slug: &str, ship_name: &str) -> usize {
        let ts = now_epoch();
        let mut conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let planned: Vec<(String, String, String)> = {
            let Ok(mut stmt) = conn.prepare(
                "SELECT group_id, item_uuid, item_json FROM ship_custom_loadout WHERE ship_slug = ?1",
            ) else {
                return 0;
            };
            stmt.query_map(params![ship_slug], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                .map(|rows| rows.filter_map(Result::ok).collect())
                .unwrap_or_default()
        };
        if planned.is_empty() {
            return 0;
        }
        let Ok(tx) = conn.transaction() else {
            return 0;
        };
        let mut committed = 0usize;
        for (gid, uuid, item_json) in &planned {
            if tx
                .execute(
                    "INSERT INTO ship_installed_profile (ship_slug, ship_name, group_id, item_uuid, item_json, updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                     ON CONFLICT(ship_slug, group_id) DO UPDATE SET
                       ship_name = excluded.ship_name,
                       item_uuid = excluded.item_uuid,
                       item_json = excluded.item_json,
                       updated_at = excluded.updated_at",
                    params![ship_slug, ship_name, gid, uuid, item_json, ts],
                )
                .is_ok()
            {
                committed += 1;
            }
        }
        let _ = tx.execute("DELETE FROM ship_custom_loadout WHERE ship_slug = ?1", params![ship_slug]);
        if committed > 0 {
            let _ = tx.execute(
                "INSERT INTO user_hangar_ships
                 (ship_slug, ship_name, status, claimed, added_at, updated_at)
                 VALUES (?1, ?2, 'STORED', 1, ?3, ?3)
                 ON CONFLICT(ship_slug) DO UPDATE SET
                   ship_name = excluded.ship_name,
                   updated_at = excluded.updated_at",
                params![ship_slug, ship_name, ts],
            );
        }
        let _ = tx.commit();
        committed
    }

    pub fn has_shopping_reminder_sent(&self, sig: &str, cooldown_secs: f64) -> bool {
        let now = now_epoch();
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let sent_at: Option<f64> = conn
            .query_row(
                "SELECT sent_at FROM shopping_reminder_sent WHERE sig = ?1",
                params![sig],
                |r| r.get(0),
            )
            .ok();
        match sent_at {
            Some(ts) => (now - ts) < cooldown_secs,
            None => false,
        }
    }

    pub fn mark_shopping_reminder_sent(&self, sig: &str) {
        let ts = now_epoch();
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let _ = conn.execute(
            "INSERT INTO shopping_reminder_sent (sig, sent_at) VALUES (?1, ?2)
             ON CONFLICT(sig) DO UPDATE SET sent_at = excluded.sent_at",
            params![sig, ts],
        );
    }

    pub fn clear_shopping_reminder_sent(&self) {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let _ = conn.execute("DELETE FROM shopping_reminder_sent", []);
    }

    // === v0.6.0 INTERACTIVE HANGAR FLEET LIFECYCLE & HARDPOINT SCHEMA ===

    pub fn upsert_ship_hardpoint_schema(
        &self,
        ship_slug: &str,
        rows: &[(String, String, String, usize, i64, i64, bool, String)],
    ) {
        if rows.is_empty() || ship_slug.trim().is_empty() {
            return;
        }
        let ts = now_epoch();
        let mut conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let Ok(tx) = conn.transaction() else {
            return;
        };
        let _ = tx.execute(
            "DELETE FROM ship_hardpoint_schema WHERE ship_slug = ?1",
            params![ship_slug],
        );
        if let Ok(mut stmt) = tx.prepare(
            "INSERT INTO ship_hardpoint_schema
             (ship_slug, group_id, label, category, slot_count, min_size, max_size, exact_size_only, stock_item_name, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        ) {
            for (gid, label, cat, cnt, min_sz, max_sz, exact_only, stock_nm) in rows {
                let _ = stmt.execute(params![
                    ship_slug,
                    gid,
                    label,
                    cat,
                    *cnt as i64,
                    min_sz,
                    max_sz,
                    if *exact_only { 1i64 } else { 0i64 },
                    stock_nm,
                    ts
                ]);
            }
        }
        let _ = tx.commit();
    }

    pub fn get_ship_hardpoint_schema(&self, ship_slug: &str) -> Vec<Value> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let Ok(mut stmt) = conn.prepare(
            "SELECT group_id, label, category, slot_count, min_size, max_size, exact_size_only, stock_item_name
             FROM ship_hardpoint_schema WHERE ship_slug = ?1 ORDER BY rowid ASC",
        ) else {
            return Vec::new();
        };
        stmt.query_map(params![ship_slug], |r| {
            Ok(json!({
                "group_id": r.get::<_, String>(0)?,
                "label": r.get::<_, String>(1)?,
                "category": r.get::<_, String>(2)?,
                "slot_count": r.get::<_, i64>(3)?,
                "min_size": r.get::<_, i64>(4)?,
                "max_size": r.get::<_, i64>(5)?,
                "exact_size_only": r.get::<_, i64>(6)? != 0,
                "stock_item_name": r.get::<_, String>(7)?,
            }))
        })
        .map(|rows| rows.filter_map(Result::ok).collect())
        .unwrap_or_default()
    }

    pub fn upsert_hangar_ship(
        &self,
        ship_slug: &str,
        ship_name: &str,
        initial_status: &str,
        location: &str,
        hardpoint_summary: &str,
    ) -> Value {
        let ts = now_epoch();
        let st_norm = match initial_status.trim().to_uppercase().as_str() {
            "ACTIVE" => "ACTIVE",
            "DESTROYED" => "DESTROYED",
            "CLAIMING" => "CLAIMING",
            "UNKNOWN" => "UNKNOWN",
            _ => "STORED",
        };
        let claimed_i = if st_norm == "DESTROYED" { 0i64 } else { 1i64 };
        {
            let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
            if st_norm == "ACTIVE" {
                let _ = conn.execute(
                    "UPDATE user_hangar_ships SET status = 'STORED', claimed = 1, updated_at = ?1
                     WHERE status = 'ACTIVE' AND ship_slug != ?2",
                    params![ts, ship_slug],
                );
            }
            let _ = conn.execute(
                "INSERT INTO user_hangar_ships
                 (ship_slug, ship_name, status, claimed, location, hardpoint_summary, added_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)
                 ON CONFLICT(ship_slug) DO UPDATE SET
                   ship_name = excluded.ship_name,
                   location = CASE WHEN excluded.location != '' THEN excluded.location ELSE user_hangar_ships.location END,
                   hardpoint_summary = CASE WHEN excluded.hardpoint_summary != '' THEN excluded.hardpoint_summary ELSE user_hangar_ships.hardpoint_summary END,
                   updated_at = excluded.updated_at",
                params![ship_slug, ship_name, st_norm, claimed_i, location, hardpoint_summary, ts],
            );
        }
        self.get_hangar_ship(ship_slug).unwrap_or_else(|| json!({"ship_slug": ship_slug, "ship_name": ship_name}))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn set_hangar_ship_status(
        &self,
        ship_slug: &str,
        ship_name: &str,
        status: &str,
        claimed: bool,
        location: Option<&str>,
        destroyed_zone: Option<&str>,
        destroyed_reason: Option<&str>,
        claim_ready_at: Option<f64>,
        claim_expedited: bool,
        hardpoint_summary: &str,
    ) -> Value {
        let ts = now_epoch();
        let st_norm = match status.trim().to_uppercase().as_str() {
            "ACTIVE" | "SPAWNED" | "FLYING" => "ACTIVE",
            "DESTROYED" | "BLOWN_UP" | "WRECKED" | "LOST" => "DESTROYED",
            "CLAIMING" | "CLAIM" | "INSURANCE" => "CLAIMING",
            "UNKNOWN" => "UNKNOWN",
            _ => "STORED",
        };
        let eff_claimed = match st_norm {
            "DESTROYED" => false,
            "CLAIMING" | "ACTIVE" | "STORED" => true,
            _ => claimed,
        };
        let loc_clean = location.map(str::trim).unwrap_or("");
        let zone_clean = destroyed_zone.map(str::trim).unwrap_or("");
        let reason_clean = destroyed_reason.map(str::trim).unwrap_or("");

        {
            let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
            if st_norm == "ACTIVE" {
                let _ = conn.execute(
                    "UPDATE user_hangar_ships SET status = 'STORED', claimed = 1, updated_at = ?1
                     WHERE status = 'ACTIVE' AND ship_slug != ?2",
                    params![ts, ship_slug],
                );
            }
            let _ = conn.execute(
                "INSERT INTO user_hangar_ships
                 (ship_slug, ship_name, status, claimed, location, hardpoint_summary, added_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)
                 ON CONFLICT(ship_slug) DO UPDATE SET
                   ship_name = excluded.ship_name,
                   hardpoint_summary = CASE WHEN excluded.hardpoint_summary != '' THEN excluded.hardpoint_summary ELSE user_hangar_ships.hardpoint_summary END,
                   updated_at = excluded.updated_at",
                params![ship_slug, ship_name, st_norm, if eff_claimed { 1i64 } else { 0i64 }, loc_clean, hardpoint_summary, ts],
            );

            match st_norm {
                "DESTROYED" => {
                    let _ = conn.execute(
                        "UPDATE user_hangar_ships SET
                           status = 'DESTROYED',
                           claimed = 0,
                           destroyed_at = ?1,
                           destroyed_zone = CASE WHEN ?2 != '' THEN ?2 ELSE destroyed_zone END,
                           destroyed_reason = CASE WHEN ?3 != '' THEN ?3 ELSE destroyed_reason END,
                           claim_started_at = NULL,
                           claim_ready_at = NULL,
                           claim_expedited = 0,
                           location = CASE WHEN ?2 != '' THEN ?2 ELSE location END,
                           updated_at = ?1
                         WHERE ship_slug = ?4",
                        params![ts, zone_clean, reason_clean, ship_slug],
                    );
                }
                "CLAIMING" => {
                    let _ = conn.execute(
                        "UPDATE user_hangar_ships SET
                           status = 'CLAIMING',
                           claimed = 1,
                           claim_started_at = ?1,
                           claim_ready_at = ?2,
                           claim_expedited = ?3,
                           location = CASE WHEN ?4 != '' THEN ?4 ELSE location END,
                           updated_at = ?1
                         WHERE ship_slug = ?5",
                        params![ts, claim_ready_at, if claim_expedited { 1i64 } else { 0i64 }, loc_clean, ship_slug],
                    );
                }
                "ACTIVE" | "STORED" => {
                    let _ = conn.execute(
                        "UPDATE user_hangar_ships SET
                           status = ?1,
                           claimed = 1,
                           destroyed_at = NULL,
                           destroyed_zone = '',
                           destroyed_reason = '',
                           claim_started_at = NULL,
                           claim_ready_at = NULL,
                           claim_expedited = 0,
                           location = CASE WHEN ?2 != '' THEN ?2 ELSE location END,
                           updated_at = ?3
                         WHERE ship_slug = ?4",
                        params![st_norm, loc_clean, ts, ship_slug],
                    );
                }
                _ => {
                    let _ = conn.execute(
                        "UPDATE user_hangar_ships SET
                           status = 'UNKNOWN',
                           claimed = ?1,
                           location = CASE WHEN ?2 != '' THEN ?2 ELSE location END,
                           updated_at = ?3
                         WHERE ship_slug = ?4",
                        params![if eff_claimed { 1i64 } else { 0i64 }, loc_clean, ts, ship_slug],
                    );
                }
            }
        }
        self.get_hangar_ship(ship_slug).unwrap_or_else(|| json!({"ship_slug": ship_slug, "ship_name": ship_name, "status": st_norm, "claimed": eff_claimed}))
    }

    pub fn remove_hangar_ship(&self, query: &str) -> Option<(String, String)> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return None;
        }
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let found: Option<(String, String)> = conn
            .query_row(
                "SELECT ship_slug, ship_name FROM user_hangar_ships
                 WHERE lower(ship_slug) = ?1 OR lower(ship_name) = ?1 OR lower(nickname) = ?1
                    OR lower(ship_name) LIKE ?2 OR lower(ship_slug) LIKE ?2
                 ORDER BY CASE WHEN lower(ship_slug) = ?1 OR lower(ship_name) = ?1 THEN 0 ELSE 1 END, length(ship_name) ASC
                 LIMIT 1",
                params![q, format!("%{q}%")],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .ok();
        let (slug, name) = found?;
        let _ = conn.execute("DELETE FROM user_hangar_ships WHERE ship_slug = ?1", params![slug]);
        let _ = conn.execute("DELETE FROM ship_installed_profile WHERE ship_slug = ?1", params![slug]);
        let _ = conn.execute("DELETE FROM ship_custom_loadout WHERE ship_slug = ?1", params![slug]);
        let _ = conn.execute("DELETE FROM ship_shopping_list WHERE purchased = 0 AND ship_slug = ?1", params![slug]);
        Some((slug, name))
    }

    pub fn complete_due_hangar_claims(&self) -> Vec<Value> {
        let now = now_epoch();
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let due: Vec<(String, String, String)> = conn
            .prepare(
                "SELECT ship_slug, ship_name, location FROM user_hangar_ships
                 WHERE status = 'CLAIMING' AND claim_ready_at IS NOT NULL AND claim_ready_at <= ?1",
            )
            .ok()
            .and_then(|mut s| {
                s.query_map(params![now], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                    .ok()
                    .map(|rows| rows.filter_map(Result::ok).collect())
            })
            .unwrap_or_default();

        let mut out = Vec::new();
        for (slug, name, loc) in due {
            let _ = conn.execute(
                "UPDATE user_hangar_ships SET
                   status = 'STORED',
                   claimed = 1,
                   destroyed_at = NULL,
                   destroyed_zone = '',
                   destroyed_reason = '',
                   claim_started_at = NULL,
                   claim_ready_at = NULL,
                   claim_expedited = 0,
                   updated_at = ?1
                 WHERE ship_slug = ?2",
                params![now, slug],
            );
            out.push(json!({
                "ship_slug": slug,
                "ship_name": name,
                "location": loc,
                "status": "STORED",
            }));
        }
        out
    }

    fn map_hangar_row(r: &rusqlite::Row<'_>, now: f64) -> rusqlite::Result<Value> {
        let status: String = r.get(3)?;
        let claimed: bool = r.get::<_, i64>(4)? != 0;
        let destroyed_at: Option<f64> = r.get(6)?;
        let claim_ready_at: Option<f64> = r.get(10)?;
        let claim_rem = claim_ready_at.map(|t| (t - now).max(0.0)).unwrap_or(0.0);
        let claim_sec = claim_rem as u64;
        let claim_fmt = if status == "CLAIMING" {
            if claim_rem <= 0.0 { "READY".to_string() } else { format!("{:02}:{:02}", claim_sec / 60, claim_sec % 60) }
        } else {
            String::new()
        };
        let destroyed_age = destroyed_at.map(|t| (now - t).max(0.0).round());
        Ok(json!({
            "ship_slug": r.get::<_, String>(0)?,
            "ship_name": r.get::<_, String>(1)?,
            "nickname": r.get::<_, String>(2)?,
            "status": status,
            "claimed": claimed,
            "location": r.get::<_, String>(5)?,
            "destroyed_at": destroyed_at,
            "destroyed_age_sec": destroyed_age,
            "destroyed_zone": r.get::<_, String>(7)?,
            "destroyed_reason": r.get::<_, String>(8)?,
            "claim_started_at": r.get::<_, Option<f64>>(9)?,
            "claim_ready_at": claim_ready_at,
            "claim_remaining_sec": (claim_rem * 10.0).round() / 10.0,
            "claim_formatted": claim_fmt,
            "claim_expedited": r.get::<_, i64>(11)? != 0,
            "hardpoint_summary": r.get::<_, String>(12)?,
            "notes": r.get::<_, String>(13)?,
            "added_at": r.get::<_, f64>(14)?,
            "updated_at": r.get::<_, f64>(15)?,
            "slots_modified": r.get::<_, i64>(16)?,
        }))
    }

    pub fn get_hangar_ship(&self, query: &str) -> Option<Value> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return None;
        }
        let _ = self.complete_due_hangar_claims();
        let now = now_epoch();
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.query_row(
            "SELECT h.ship_slug, h.ship_name, h.nickname, h.status, h.claimed, h.location,
                    h.destroyed_at, h.destroyed_zone, h.destroyed_reason,
                    h.claim_started_at, h.claim_ready_at, h.claim_expedited,
                    h.hardpoint_summary, h.notes, h.added_at, h.updated_at,
                    (SELECT COUNT(*) FROM ship_installed_profile p WHERE p.ship_slug = h.ship_slug)
             FROM user_hangar_ships h
             WHERE lower(h.ship_slug) = ?1 OR lower(h.ship_name) = ?1 OR lower(h.nickname) = ?1
                OR lower(h.ship_name) LIKE ?2 OR lower(h.ship_slug) LIKE ?2
             ORDER BY CASE WHEN lower(h.ship_slug) = ?1 OR lower(h.ship_name) = ?1 THEN 0 ELSE 1 END, length(h.ship_name) ASC
             LIMIT 1",
            params![q, format!("%{q}%")],
            |r| Self::map_hangar_row(r, now),
        )
        .ok()
    }

    pub fn list_hangar_ships(&self) -> Vec<Value> {
        let _ = self.complete_due_hangar_claims();
        let now = now_epoch();
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let Ok(mut stmt) = conn.prepare(
            "SELECT h.ship_slug, h.ship_name, h.nickname, h.status, h.claimed, h.location,
                    h.destroyed_at, h.destroyed_zone, h.destroyed_reason,
                    h.claim_started_at, h.claim_ready_at, h.claim_expedited,
                    h.hardpoint_summary, h.notes, h.added_at, h.updated_at,
                    (SELECT COUNT(*) FROM ship_installed_profile p WHERE p.ship_slug = h.ship_slug)
             FROM user_hangar_ships h
             ORDER BY CASE h.status
                WHEN 'ACTIVE' THEN 0
                WHEN 'DESTROYED' THEN 1
                WHEN 'CLAIMING' THEN 2
                WHEN 'STORED' THEN 3
                ELSE 4
             END, h.ship_name ASC",
        ) else {
            return Vec::new();
        };
        stmt.query_map([], |r| Self::map_hangar_row(r, now))
            .map(|rows| rows.filter_map(Result::ok).collect())
            .unwrap_or_default()
    }

    // === v0.7.0 ECONOMY PRICE DATABASE & TRADE ROUTE PLANS ===

    pub fn bulk_upsert_uex_terminals(&self, rows: &[EconomyTerminalRow]) -> usize {
        if rows.is_empty() {
            return 0;
        }
        let mut conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let Ok(tx) = conn.transaction() else {
            return 0;
        };
        let mut count = 0usize;
        if let Ok(mut stmt) = tx.prepare(
            "INSERT INTO economy_terminals
             (terminal_id, name, display_name, nickname, star_system, planet, moon, city,
              space_station, outpost, location_kind, is_nqa, is_auto_load, has_freight_elevator,
              max_container_size, is_player_owned, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)
             ON CONFLICT(terminal_id) DO UPDATE SET
               name = excluded.name,
               display_name = excluded.display_name,
               nickname = excluded.nickname,
               star_system = excluded.star_system,
               planet = excluded.planet,
               moon = excluded.moon,
               city = excluded.city,
               space_station = excluded.space_station,
               outpost = excluded.outpost,
               location_kind = excluded.location_kind,
               is_nqa = excluded.is_nqa,
               is_auto_load = excluded.is_auto_load,
               has_freight_elevator = excluded.has_freight_elevator,
               max_container_size = excluded.max_container_size,
               is_player_owned = excluded.is_player_owned,
               updated_at = excluded.updated_at",
        ) {
            for t in rows {
                if stmt
                    .execute(params![
                        t.terminal_id,
                        t.name,
                        t.display_name,
                        t.nickname,
                        t.star_system,
                        t.planet,
                        t.moon,
                        t.city,
                        t.space_station,
                        t.outpost,
                        t.location_kind,
                        if t.is_nqa { 1i64 } else { 0i64 },
                        if t.is_auto_load { 1i64 } else { 0i64 },
                        if t.has_freight_elevator { 1i64 } else { 0i64 },
                        t.max_container_size,
                        if t.is_player_owned { 1i64 } else { 0i64 },
                        t.updated_at,
                    ])
                    .is_ok()
                {
                    count += 1;
                }
            }
        }
        let _ = tx.commit();
        count
    }

    pub fn list_economy_terminal_rows(&self) -> Vec<EconomyTerminalRow> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let Ok(mut stmt) = conn.prepare(
            "SELECT terminal_id, name, display_name, nickname, star_system, planet, moon,
                    city, space_station, outpost, location_kind, is_nqa, is_auto_load,
                    has_freight_elevator, max_container_size, is_player_owned, updated_at
             FROM economy_terminals WHERE is_player_owned = 0 LIMIT 1500",
        ) else {
            return Vec::new();
        };
        stmt.query_map([], |r| {
            Ok(EconomyTerminalRow {
                terminal_id: r.get(0)?,
                name: r.get(1)?,
                display_name: r.get(2)?,
                nickname: r.get(3)?,
                star_system: r.get(4)?,
                planet: r.get(5)?,
                moon: r.get(6)?,
                city: r.get(7)?,
                space_station: r.get(8)?,
                outpost: r.get(9)?,
                location_kind: r.get(10)?,
                is_nqa: r.get::<_, i64>(11)? != 0,
                is_auto_load: r.get::<_, i64>(12)? != 0,
                has_freight_elevator: r.get::<_, i64>(13)? != 0,
                max_container_size: r.get(14)?,
                is_player_owned: r.get::<_, i64>(15)? != 0,
                updated_at: r.get(16)?,
            })
        })
        .map(|rows| rows.filter_map(Result::ok).collect())
        .unwrap_or_default()
    }

    /// Upsert UEX baseline price quotes while NEVER overwriting pilot_observed columns.
    pub fn bulk_upsert_uex_prices(&self, rows: &[EconomyPriceRow]) -> usize {
        if rows.is_empty() {
            return 0;
        }
        let mut conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let Ok(tx) = conn.transaction() else {
            return 0;
        };
        let mut count = 0usize;
        if let Ok(mut stmt) = tx.prepare(
            "INSERT INTO economy_prices
             (commodity_key, terminal_key, commodity_name, terminal_name, terminal_id,
              star_system, planet, location_kind, is_nqa, is_auto_load, container_sizes,
              uex_price_buy, uex_price_sell, uex_scu_buy, uex_scu_sell_stock,
              uex_updated_at, uex_synced_at, pilot_price_buy, pilot_price_sell,
              pilot_scu_available, pilot_observed_at, pilot_notes)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, NULL, NULL, NULL, NULL, '')
             ON CONFLICT(commodity_key, terminal_key) DO UPDATE SET
               commodity_name = excluded.commodity_name,
               terminal_name = excluded.terminal_name,
               terminal_id = CASE WHEN excluded.terminal_id > 0 THEN excluded.terminal_id ELSE economy_prices.terminal_id END,
               star_system = CASE WHEN excluded.star_system != '' THEN excluded.star_system ELSE economy_prices.star_system END,
               planet = CASE WHEN excluded.planet != '' THEN excluded.planet ELSE economy_prices.planet END,
               location_kind = CASE WHEN excluded.location_kind != '' THEN excluded.location_kind ELSE economy_prices.location_kind END,
               is_nqa = excluded.is_nqa,
               is_auto_load = excluded.is_auto_load,
               container_sizes = CASE WHEN excluded.container_sizes != '' THEN excluded.container_sizes ELSE economy_prices.container_sizes END,
               uex_price_buy = excluded.uex_price_buy,
               uex_price_sell = excluded.uex_price_sell,
               uex_scu_buy = excluded.uex_scu_buy,
               uex_scu_sell_stock = excluded.uex_scu_sell_stock,
               uex_updated_at = excluded.uex_updated_at,
               uex_synced_at = excluded.uex_synced_at",
        ) {
            for r in rows {
                if stmt
                    .execute(params![
                        r.commodity_key,
                        r.terminal_key,
                        r.commodity_name,
                        r.terminal_name,
                        r.terminal_id,
                        r.star_system,
                        r.planet,
                        r.location_kind,
                        if r.is_nqa { 1i64 } else { 0i64 },
                        if r.is_auto_load { 1i64 } else { 0i64 },
                        r.container_sizes,
                        r.uex_price_buy,
                        r.uex_price_sell,
                        r.uex_scu_buy,
                        r.uex_scu_sell_stock,
                        r.uex_updated_at,
                        r.uex_synced_at,
                    ])
                    .is_ok()
                {
                    count += 1;
                }
            }
        }
        let _ = tx.commit();
        count
    }

    fn map_economy_price_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<EconomyPriceRow> {
        Ok(EconomyPriceRow {
            commodity_key: r.get(0)?,
            terminal_key: r.get(1)?,
            commodity_name: r.get(2)?,
            terminal_name: r.get(3)?,
            terminal_id: r.get(4)?,
            star_system: r.get(5)?,
            planet: r.get(6)?,
            location_kind: r.get(7)?,
            is_nqa: r.get::<_, i64>(8)? != 0,
            is_auto_load: r.get::<_, i64>(9)? != 0,
            container_sizes: r.get(10)?,
            uex_price_buy: r.get(11)?,
            uex_price_sell: r.get(12)?,
            uex_scu_buy: r.get(13)?,
            uex_scu_sell_stock: r.get(14)?,
            uex_updated_at: r.get(15)?,
            uex_synced_at: r.get(16)?,
            pilot_price_buy: r.get(17)?,
            pilot_price_sell: r.get(18)?,
            pilot_scu_available: r.get(19)?,
            pilot_observed_at: r.get(20)?,
            pilot_notes: r.get(21)?,
        })
    }

    /// Resolve a user location phrase like "Area18 TDD" to canonical `(terminal_key, terminal_name, star_system, planet, location_kind, is_nqa, is_auto_load, terminal_id)`.
    /// Always prefers active trading terminals in `economy_prices` before falling back to idle `economy_terminals`.
    pub fn resolve_canonical_economy_terminal(
        &self,
        query: &str,
    ) -> Option<(String, String, String, String, String, bool, bool, i64)> {
        let q = query.trim();
        if q.is_empty() {
            return None;
        }
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let mut best_active: Option<(i32, (String, String, String, String, String, bool, bool, i64))> = None;

        if let Ok(mut stmt) = conn.prepare(
            "SELECT DISTINCT p.terminal_key, p.terminal_name, p.star_system, p.planet, p.location_kind,
                    p.is_nqa, p.is_auto_load, p.terminal_id,
                    COALESCE(t.display_name, ''), COALESCE(t.nickname, ''), COALESCE(t.moon, ''),
                    COALESCE(t.city, ''), COALESCE(t.space_station, ''), COALESCE(t.outpost, '')
             FROM economy_prices p
             LEFT JOIN economy_terminals t ON t.terminal_id = p.terminal_id AND p.terminal_id > 0",
        ) {
            if let Ok(rows) = stmt.query_map([], |r| {
                Ok((
                    (
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, String>(4)?,
                        r.get::<_, i64>(5)? != 0,
                        r.get::<_, i64>(6)? != 0,
                        r.get::<_, i64>(7)?,
                    ),
                    r.get::<_, String>(8)?,
                    r.get::<_, String>(9)?,
                    r.get::<_, String>(10)?,
                    r.get::<_, String>(11)?,
                    r.get::<_, String>(12)?,
                    r.get::<_, String>(13)?,
                ))
            }) {
                for (row, dname, nick, moon, city, stn, outp) in rows.filter_map(Result::ok) {
                    let sc = econ_location_match_score(
                        q,
                        &[&row.1, &row.3, &dname, &nick, &moon, &city, &stn, &outp],
                    );
                    if sc >= 55 && best_active.as_ref().map(|b| sc > b.0).unwrap_or(true) {
                        best_active = Some((sc, row));
                    }
                }
            }
        }

        if let Some((_, active_hit)) = best_active {
            return Some(active_hit);
        }

        let mut best_idle: Option<(i32, (String, String, String, String, String, bool, bool, i64))> = None;
        if let Ok(mut stmt) = conn.prepare(
            "SELECT terminal_id, name, display_name, nickname, star_system, planet, moon, city,
                    space_station, outpost, location_kind, is_nqa, is_auto_load
             FROM economy_terminals WHERE is_player_owned = 0",
        ) {
            if let Ok(rows) = stmt.query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, String>(6)?,
                    r.get::<_, String>(7)?,
                    r.get::<_, String>(8)?,
                    r.get::<_, String>(9)?,
                    r.get::<_, String>(10)?,
                    r.get::<_, i64>(11)? != 0,
                    r.get::<_, i64>(12)? != 0,
                ))
            }) {
                for row in rows.filter_map(Result::ok) {
                    let sc = econ_location_match_score(
                        q,
                        &[
                            &row.1, &row.2, &row.3, &row.5, &row.6, &row.7, &row.8, &row.9,
                        ],
                    );
                    if sc >= 55 && best_idle.as_ref().map(|b| sc > b.0).unwrap_or(true) {
                        let tkey = normalize_econ_key(&row.1);
                        best_idle = Some((
                            sc,
                            (tkey, row.1, row.4, row.5, row.10, row.11, row.12, row.0),
                        ));
                    }
                }
            }
        }

        best_idle.map(|(_, v)| v)
    }

    pub fn resolve_canonical_commodity_name(&self, query: &str) -> Option<String> {
        let q_norm = normalize_econ_key(query);
        if q_norm.is_empty() {
            return None;
        }
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let Ok(mut stmt) = conn.prepare("SELECT DISTINCT commodity_name FROM economy_prices") else {
            return None;
        };
        let names: Vec<String> = stmt
            .query_map([], |r| r.get::<_, String>(0))
            .map(|rows| rows.filter_map(Result::ok).collect())
            .unwrap_or_default();
        if let Some(exact) = names.iter().find(|n| normalize_econ_key(n) == q_norm) {
            return Some(exact.clone());
        }
        if let Some(pref) = names
            .iter()
            .find(|n| normalize_econ_key(n).starts_with(&q_norm))
        {
            return Some(pref.clone());
        }
        names
            .into_iter()
            .filter(|n| normalize_econ_key(n).contains(&q_norm))
            .min_by_key(|n| n.len())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn record_economy_observation(
        &self,
        commodity: &str,
        terminal: &str,
        planet: &str,
        action_kind: &str,
        price_buy: Option<f64>,
        price_sell: Option<f64>,
        scu: f64,
        notes: &str,
    ) -> Result<Value, String> {
        let raw_comm = commodity.trim();
        let raw_term = terminal.trim();
        if raw_comm.is_empty() {
            return Err("Specify a commodity name to log an economy observation.".into());
        }
        if raw_term.is_empty() {
            return Err("Specify a terminal or outpost name to log an economy observation.".into());
        }
        let mut buy_clean = price_buy.filter(|&p| p.is_finite() && p > 0.0);
        let mut sell_clean = price_sell.filter(|&p| p.is_finite() && p > 0.0);
        if buy_clean.is_none() && sell_clean.is_none() {
            return Err(
                "Provide at least one positive buy or sell price (aUEC per SCU) to log an observation.".into(),
            );
        }

        let canon_comm = self
            .resolve_canonical_commodity_name(raw_comm)
            .unwrap_or_else(|| raw_comm.to_string());
        let ckey = normalize_econ_key(&canon_comm);

        let term_meta = self.resolve_canonical_economy_terminal(raw_term);
        let (tkey, tname, sys, resolved_planet, lkind, is_nqa, is_auto_load, tid) =
            if let Some(m) = term_meta {
                m
            } else {
                (
                    normalize_econ_key(raw_term),
                    raw_term.to_string(),
                    "Stanton".to_string(),
                    planet.trim().to_string(),
                    if raw_term.to_lowercase().contains("tdd") {
                        "city".to_string()
                    } else if raw_term.to_lowercase().contains("station")
                        || raw_term.to_lowercase().contains("admin")
                    {
                        "station".to_string()
                    } else {
                        "outpost".to_string()
                    },
                    raw_term.to_lowercase().contains("grim")
                        || raw_term.to_lowercase().contains("brio"),
                    true,
                    0,
                )
            };
        let eff_planet = if !resolved_planet.trim().is_empty() {
            resolved_planet
        } else {
            planet.trim().to_string()
        };

        let ts = now_epoch();
        let act_norm = match action_kind.trim().to_uppercase().as_str() {
            "BUY" | "BOUGHT" => "BUY",
            "SELL" | "SOLD" => "SELL",
            _ => "OBSERVE",
        };
        let scu_clean = scu.max(0.0);
        let obs_id = format!("obs_{}", &Uuid::new_v4().simple().to_string()[..10]);
        let note_clean = notes.trim();
        let total_auec: i64;

        {
            let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
            if act_norm == "OBSERVE" && (buy_clean.is_some() ^ sell_clean.is_some()) {
                if let Ok((ub, us)) = conn.query_row(
                    "SELECT uex_price_buy, uex_price_sell FROM economy_prices
                     WHERE commodity_key = ?1 AND terminal_key = ?2",
                    params![ckey, tkey],
                    |r| Ok((r.get::<_, f64>(0)?, r.get::<_, f64>(1)?)),
                ) {
                    if ub <= 0.0 && us > 0.0 && buy_clean.is_some() && sell_clean.is_none() {
                        sell_clean = buy_clean.take();
                    } else if ub > 0.0 && us <= 0.0 && sell_clean.is_some() && buy_clean.is_none() {
                        buy_clean = sell_clean.take();
                    }
                }
            }
            total_auec = match act_norm {
                "BUY" => buy_clean.map(|p| (p * scu_clean).round() as i64).unwrap_or(0),
                "SELL" => sell_clean.map(|p| (p * scu_clean).round() as i64).unwrap_or(0),
                _ => 0,
            };
            let _ = conn.execute(
                "INSERT INTO economy_prices
                 (commodity_key, terminal_key, commodity_name, terminal_name, terminal_id,
                  star_system, planet, location_kind, is_nqa, is_auto_load, container_sizes,
                  uex_price_buy, uex_price_sell, uex_scu_buy, uex_scu_sell_stock,
                  uex_updated_at, uex_synced_at,
                  pilot_price_buy, pilot_price_sell, pilot_scu_available, pilot_observed_at, pilot_notes)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, '', 0, 0, 0, 0, 0, 0, ?11, ?12, NULL, ?13, ?14)
                 ON CONFLICT(commodity_key, terminal_key) DO UPDATE SET
                   pilot_price_buy = COALESCE(excluded.pilot_price_buy, economy_prices.pilot_price_buy),
                   pilot_price_sell = COALESCE(excluded.pilot_price_sell, economy_prices.pilot_price_sell),
                   pilot_observed_at = excluded.pilot_observed_at,
                   pilot_notes = CASE WHEN excluded.pilot_notes != '' THEN excluded.pilot_notes ELSE economy_prices.pilot_notes END",
                params![
                    ckey,
                    tkey,
                    canon_comm,
                    tname,
                    tid,
                    sys,
                    eff_planet,
                    lkind,
                    if is_nqa { 1i64 } else { 0i64 },
                    if is_auto_load { 1i64 } else { 0i64 },
                    buy_clean,
                    sell_clean,
                    ts,
                    note_clean,
                ],
            );
            let _ = conn.execute(
                "INSERT INTO economy_observations
                 (id, commodity_name, terminal_name, planet, action_kind, price_buy, price_sell, scu, total_auec, notes, observed_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    obs_id,
                    canon_comm,
                    tname,
                    eff_planet,
                    act_norm,
                    buy_clean,
                    sell_clean,
                    scu_clean,
                    total_auec,
                    note_clean,
                    ts,
                ],
            );
        }

        Ok(json!({
            "id": obs_id,
            "commodity_name": canon_comm,
            "terminal_name": tname,
            "terminal_key": tkey,
            "planet": eff_planet,
            "star_system": sys,
            "action_kind": act_norm,
            "price_buy": buy_clean,
            "price_sell": sell_clean,
            "scu": scu_clean,
            "total_auec": total_auec,
            "observed_at": ts,
        }))
    }

    pub fn clear_pilot_observation(&self, commodity: &str, terminal: &str) -> usize {
        let canon_comm = self
            .resolve_canonical_commodity_name(commodity)
            .unwrap_or_else(|| commodity.trim().to_string());
        let ckey = normalize_econ_key(&canon_comm);
        let term_key = self
            .resolve_canonical_economy_terminal(terminal)
            .map(|m| m.0)
            .unwrap_or_else(|| normalize_econ_key(terminal));
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let mut cleared = 0usize;
        if ckey.is_empty() && term_key.is_empty() {
            return 0;
        }
        if !ckey.is_empty() && !term_key.is_empty() {
            cleared += conn
                .execute(
                    "UPDATE economy_prices
                     SET pilot_price_buy = NULL, pilot_price_sell = NULL, pilot_scu_available = NULL, pilot_observed_at = NULL, pilot_notes = ''
                     WHERE commodity_key = ?1 AND terminal_key = ?2 AND pilot_observed_at IS NOT NULL",
                    params![ckey, term_key],
                )
                .unwrap_or(0);
            let _ = conn.execute(
                "DELETE FROM economy_observations WHERE lower(commodity_name) = ?1 AND lower(terminal_name) LIKE ?2",
                params![ckey, format!("%{}%", term_key)],
            );
            let _ = conn.execute(
                "DELETE FROM economy_prices WHERE commodity_key = ?1 AND terminal_key = ?2 AND uex_updated_at <= 0 AND uex_synced_at <= 0 AND pilot_observed_at IS NULL",
                params![ckey, term_key],
            );
        }
        cleared
    }

    pub fn query_economy_prices(
        &self,
        commodity_query: &str,
        location_query: &str,
        limit: usize,
    ) -> Vec<EconomyPriceRow> {
        let cq = normalize_econ_key(commodity_query);
        let lq = location_query.trim();
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());

        // Map terminal metadata for richer location matching (moon, city, display_name, etc.)
        let mut term_aliases: HashMap<String, Vec<String>> = HashMap::new();
        if let Ok(mut tstmt) = conn.prepare(
            "SELECT name, display_name, nickname, star_system, planet, moon, city, space_station, outpost
             FROM economy_terminals",
        ) {
            if let Ok(rows) = tstmt.query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    vec![
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, String>(4)?,
                        r.get::<_, String>(5)?,
                        r.get::<_, String>(6)?,
                        r.get::<_, String>(7)?,
                        r.get::<_, String>(8)?,
                    ],
                ))
            }) {
                for (name, extra) in rows.filter_map(Result::ok) {
                    term_aliases.insert(normalize_econ_key(&name), extra);
                }
            }
        }

        let sql = "SELECT commodity_key, terminal_key, commodity_name, terminal_name, terminal_id,
                          star_system, planet, location_kind, is_nqa, is_auto_load, container_sizes,
                          uex_price_buy, uex_price_sell, uex_scu_buy, uex_scu_sell_stock,
                          uex_updated_at, uex_synced_at,
                          pilot_price_buy, pilot_price_sell, pilot_scu_available, pilot_observed_at, pilot_notes
                   FROM economy_prices";
        let Ok(mut stmt) = conn.prepare(sql) else {
            return Vec::new();
        };
        let all: Vec<EconomyPriceRow> = stmt
            .query_map([], Self::map_economy_price_row)
            .map(|rows| rows.filter_map(Result::ok).collect())
            .unwrap_or_default();

        let mut scored: Vec<(i32, f64, EconomyPriceRow)> = Vec::new();
        for row in all {
            if !cq.is_empty() && !row.commodity_key.contains(&cq) && !cq.contains(&row.commodity_key)
            {
                continue;
            }
            let c_score = if cq.is_empty() {
                10
            } else if row.commodity_key == cq {
                100
            } else if row.commodity_key.starts_with(&cq) {
                70
            } else {
                40
            };

            let l_score = if lq.is_empty() {
                10
            } else {
                let mut parts: Vec<&str> = vec![&row.terminal_name, &row.planet, &row.star_system];
                if let Some(extra) = term_aliases.get(&row.terminal_key) {
                    for s in extra {
                        parts.push(s.as_str());
                    }
                }
                econ_location_match_score(lq, &parts)
            };
            if !lq.is_empty() && l_score <= 0 {
                continue;
            }

            let obs_bonus = if row.pilot_observed_at.is_some() { 50 } else { 0 };
            let freshest = row
                .pilot_observed_at
                .unwrap_or(0.0)
                .max(row.uex_updated_at);
            scored.push((c_score + l_score + obs_bonus, freshest, row));
        }

        scored.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal))
        });
        scored.into_iter().take(limit.max(1)).map(|x| x.2).collect()
    }

    pub fn list_economy_prices_for_routing(
        &self,
        system_filter: &str,
        allow_illegal: bool,
        commodity_filter: &str,
    ) -> Vec<EconomyPriceRow> {
        let sys_low = system_filter.trim().to_lowercase();
        let com_raw = normalize_econ_key(commodity_filter);
        let com_low = if matches!(
            com_raw.as_str(),
            "any" | "all" | "none" | "legal" | "safe" | "legal goods" | "safe legal" | "safe legal goods" | "anything" | "best" | "highest"
        ) {
            String::new()
        } else {
            com_raw
        };
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let Ok(mut stmt) = conn.prepare(
            "SELECT commodity_key, terminal_key, commodity_name, terminal_name, terminal_id,
                    star_system, planet, location_kind, is_nqa, is_auto_load, container_sizes,
                    uex_price_buy, uex_price_sell, uex_scu_buy, uex_scu_sell_stock,
                    uex_updated_at, uex_synced_at,
                    pilot_price_buy, pilot_price_sell, pilot_scu_available, pilot_observed_at, pilot_notes
             FROM economy_prices",
        ) else {
            return Vec::new();
        };
        stmt.query_map([], Self::map_economy_price_row)
            .map(|rows| {
                rows.filter_map(Result::ok)
                    .filter(|r| {
                        if !allow_illegal && r.is_nqa {
                            return false;
                        }
                        if !sys_low.is_empty() && !r.star_system.to_lowercase().contains(&sys_low) {
                            return false;
                        }
                        if !com_low.is_empty() && !r.commodity_key.contains(&com_low) {
                            return false;
                        }
                        true
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn list_recent_economy_observations(&self, limit: usize) -> Vec<Value> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let Ok(mut stmt) = conn.prepare(
            "SELECT id, commodity_name, terminal_name, planet, action_kind, price_buy, price_sell, scu, total_auec, notes, observed_at
             FROM economy_observations ORDER BY observed_at DESC LIMIT ?1",
        ) else {
            return Vec::new();
        };
        stmt.query_map(params![limit.max(1) as i64], |r| {
            Ok(json!({
                "id": r.get::<_, String>(0)?,
                "commodity_name": r.get::<_, String>(1)?,
                "terminal_name": r.get::<_, String>(2)?,
                "planet": r.get::<_, String>(3)?,
                "action_kind": r.get::<_, String>(4)?,
                "price_buy": r.get::<_, Option<f64>>(5)?,
                "price_sell": r.get::<_, Option<f64>>(6)?,
                "scu": r.get::<_, f64>(7)?,
                "total_auec": r.get::<_, i64>(8)?,
                "notes": r.get::<_, String>(9)?,
                "observed_at": r.get::<_, f64>(10)?,
            }))
        })
        .map(|rows| rows.filter_map(Result::ok).collect())
        .unwrap_or_default()
    }

    pub fn economy_stats(&self) -> Value {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let terminal_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM economy_terminals", [], |r| r.get(0))
            .unwrap_or(0);
        let price_row_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM economy_prices", [], |r| r.get(0))
            .unwrap_or(0);
        let pilot_override_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM economy_prices WHERE pilot_observed_at IS NOT NULL",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let pilot_observation_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM economy_observations", [], |r| r.get(0))
            .unwrap_or(0);
        let last_uex_sync_at: f64 = conn
            .query_row("SELECT COALESCE(MAX(uex_synced_at), 0.0) FROM economy_prices", [], |r| r.get(0))
            .unwrap_or(0.0);
        let newest_uex_report_at: f64 = conn
            .query_row("SELECT COALESCE(MAX(uex_updated_at), 0.0) FROM economy_prices", [], |r| r.get(0))
            .unwrap_or(0.0);
        let newest_pilot_observed_at: f64 = conn
            .query_row(
                "SELECT COALESCE(MAX(pilot_observed_at), 0.0) FROM economy_prices",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0.0);
        json!({
            "terminal_count": terminal_count,
            "price_row_count": price_row_count,
            "pilot_override_count": pilot_override_count,
            "pilot_observation_count": pilot_observation_count,
            "last_uex_sync_at": last_uex_sync_at,
            "newest_uex_report_at": newest_uex_report_at,
            "newest_pilot_observed_at": newest_pilot_observed_at,
        })
    }

    pub fn upsert_trade_plan(&self, plan: &TradePlanRecord) -> Value {
        let ts = now_epoch();
        let st_norm = match plan.status.trim().to_uppercase().as_str() {
            "PLANNING" => "PLANNING",
            "ACTIVE" => "ACTIVE",
            "COMPLETED" => "COMPLETED",
            "CANCELLED" => "CANCELLED",
            _ => "PLANNING",
        };
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        if matches!(st_norm, "PLANNING" | "ACTIVE") {
            let _ = conn.execute(
                "UPDATE trade_plans SET status = 'CANCELLED', updated_at = ?1
                 WHERE id != ?2 AND status IN ('PLANNING', 'ACTIVE')",
                params![ts, plan.id],
            );
        }
        let created = if plan.created_at > 0.0 { plan.created_at } else { ts };
        let _ = conn.execute(
            "INSERT INTO trade_plans
             (id, status, title, ship_name, cargo_scu, budget_auec, starting_location,
              system_filter, allow_illegal, max_risk, commodity_preference, num_legs,
              legs_json, current_leg_index, est_total_profit_auec, est_total_minutes,
              est_auec_per_hour, realized_profit_auec, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20)
             ON CONFLICT(id) DO UPDATE SET
               status = excluded.status,
               title = excluded.title,
               ship_name = excluded.ship_name,
               cargo_scu = excluded.cargo_scu,
               budget_auec = excluded.budget_auec,
               starting_location = excluded.starting_location,
               system_filter = excluded.system_filter,
               allow_illegal = excluded.allow_illegal,
               max_risk = excluded.max_risk,
               commodity_preference = excluded.commodity_preference,
               num_legs = excluded.num_legs,
               legs_json = excluded.legs_json,
               current_leg_index = excluded.current_leg_index,
               est_total_profit_auec = excluded.est_total_profit_auec,
               est_total_minutes = excluded.est_total_minutes,
               est_auec_per_hour = excluded.est_auec_per_hour,
               realized_profit_auec = excluded.realized_profit_auec,
               updated_at = excluded.updated_at",
            params![
                plan.id,
                st_norm,
                plan.title,
                plan.ship_name,
                plan.cargo_scu,
                plan.budget_auec,
                plan.starting_location,
                plan.system_filter,
                if plan.allow_illegal { 1i64 } else { 0i64 },
                plan.max_risk,
                plan.commodity_preference,
                plan.num_legs,
                plan.legs_json,
                plan.current_leg_index,
                plan.est_total_profit_auec,
                plan.est_total_minutes,
                plan.est_auec_per_hour,
                plan.realized_profit_auec,
                created,
                ts,
            ],
        );
        let legs: Value = serde_json::from_str(&plan.legs_json).unwrap_or_else(|_| json!([]));
        json!({
            "id": plan.id,
            "status": st_norm,
            "title": plan.title,
            "ship_name": plan.ship_name,
            "cargo_scu": plan.cargo_scu,
            "budget_auec": plan.budget_auec,
            "starting_location": plan.starting_location,
            "system_filter": plan.system_filter,
            "allow_illegal": plan.allow_illegal,
            "max_risk": plan.max_risk,
            "commodity_preference": plan.commodity_preference,
            "num_legs": plan.num_legs,
            "legs": legs,
            "current_leg_index": plan.current_leg_index,
            "est_total_profit_auec": plan.est_total_profit_auec,
            "est_total_minutes": plan.est_total_minutes,
            "est_auec_per_hour": plan.est_auec_per_hour,
            "realized_profit_auec": plan.realized_profit_auec,
            "created_at": created,
            "updated_at": ts,
        })
    }

    fn map_trade_plan_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<TradePlanRecord> {
        Ok(TradePlanRecord {
            id: r.get(0)?,
            status: r.get(1)?,
            title: r.get(2)?,
            ship_name: r.get(3)?,
            cargo_scu: r.get(4)?,
            budget_auec: r.get(5)?,
            starting_location: r.get(6)?,
            system_filter: r.get(7)?,
            allow_illegal: r.get::<_, i64>(8)? != 0,
            max_risk: r.get(9)?,
            commodity_preference: r.get(10)?,
            num_legs: r.get(11)?,
            legs_json: r.get(12)?,
            current_leg_index: r.get(13)?,
            est_total_profit_auec: r.get(14)?,
            est_total_minutes: r.get(15)?,
            est_auec_per_hour: r.get(16)?,
            realized_profit_auec: r.get(17)?,
            created_at: r.get(18)?,
            updated_at: r.get(19)?,
        })
    }

    pub fn get_active_trade_plan(&self) -> Option<TradePlanRecord> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.query_row(
            "SELECT id, status, title, ship_name, cargo_scu, budget_auec, starting_location,
                    system_filter, allow_illegal, max_risk, commodity_preference, num_legs,
                    legs_json, current_leg_index, est_total_profit_auec, est_total_minutes,
                    est_auec_per_hour, realized_profit_auec, created_at, updated_at
             FROM trade_plans
             WHERE status IN ('ACTIVE', 'PLANNING')
             ORDER BY CASE status WHEN 'ACTIVE' THEN 0 ELSE 1 END, updated_at DESC
             LIMIT 1",
            [],
            Self::map_trade_plan_row,
        )
        .ok()
    }

    pub fn list_trade_plans(&self, limit: usize) -> Vec<Value> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let Ok(mut stmt) = conn.prepare(
            "SELECT id, status, title, ship_name, cargo_scu, budget_auec, starting_location,
                    system_filter, allow_illegal, max_risk, commodity_preference, num_legs,
                    legs_json, current_leg_index, est_total_profit_auec, est_total_minutes,
                    est_auec_per_hour, realized_profit_auec, created_at, updated_at
             FROM trade_plans ORDER BY updated_at DESC LIMIT ?1",
        ) else {
            return Vec::new();
        };
        stmt.query_map(params![limit.max(1) as i64], Self::map_trade_plan_row)
            .map(|rows| {
                rows.filter_map(Result::ok)
                    .map(|p| {
                        let legs: Value =
                            serde_json::from_str(&p.legs_json).unwrap_or_else(|_| json!([]));
                        json!({
                            "id": p.id,
                            "status": p.status,
                            "title": p.title,
                            "ship_name": p.ship_name,
                            "cargo_scu": p.cargo_scu,
                            "budget_auec": p.budget_auec,
                            "starting_location": p.starting_location,
                            "system_filter": p.system_filter,
                            "allow_illegal": p.allow_illegal,
                            "max_risk": p.max_risk,
                            "commodity_preference": p.commodity_preference,
                            "num_legs": p.num_legs,
                            "legs": legs,
                            "current_leg_index": p.current_leg_index,
                            "est_total_profit_auec": p.est_total_profit_auec,
                            "est_total_minutes": p.est_total_minutes,
                            "est_auec_per_hour": p.est_auec_per_hour,
                            "realized_profit_auec": p.realized_profit_auec,
                            "created_at": p.created_at,
                            "updated_at": p.updated_at,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn cancel_active_trade_plans(&self) -> usize {
        let ts = now_epoch();
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.execute(
            "UPDATE trade_plans SET status = 'CANCELLED', updated_at = ?1 WHERE status IN ('PLANNING', 'ACTIVE')",
            params![ts],
        )
        .unwrap_or(0)
    }

    pub fn delete_trade_plan(&self, plan_id: &str) -> bool {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.execute("DELETE FROM trade_plans WHERE id = ?1", params![plan_id])
            .map(|n| n > 0)
            .unwrap_or(false)
    }

    pub fn get_api_snapshot(&self, source: &str) -> Option<ApiSnapshotRow> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.query_row(
            "SELECT source, fingerprint, version_label, snapshot_json, proto_text, updated_at
             FROM api_schema_snapshots WHERE source = ?1",
            params![source],
            |r| {
                Ok(ApiSnapshotRow {
                    source: r.get(0)?,
                    fingerprint: r.get(1)?,
                    version_label: r.get(2)?,
                    snapshot_json: r.get(3)?,
                    proto_text: r.get(4)?,
                    updated_at: r.get(5)?,
                })
            },
        )
        .ok()
    }

    pub fn list_api_snapshots(&self) -> Vec<ApiSnapshotRow> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let Ok(mut stmt) = conn.prepare(
            "SELECT source, fingerprint, version_label, snapshot_json, proto_text, updated_at
             FROM api_schema_snapshots ORDER BY source ASC",
        ) else {
            return Vec::new();
        };
        stmt.query_map([], |r| {
            Ok(ApiSnapshotRow {
                source: r.get(0)?,
                fingerprint: r.get(1)?,
                version_label: r.get(2)?,
                snapshot_json: r.get(3)?,
                proto_text: r.get(4)?,
                updated_at: r.get(5)?,
            })
        })
        .map(|rows| rows.filter_map(Result::ok).collect())
        .unwrap_or_default()
    }

    pub fn upsert_api_snapshot(
        &self,
        source: &str,
        fingerprint: &str,
        version_label: &str,
        snapshot_json: &str,
        proto_text: &str,
    ) {
        let ts = now_epoch();
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let _ = conn.execute(
            "INSERT INTO api_schema_snapshots
             (source, fingerprint, version_label, snapshot_json, proto_text, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(source) DO UPDATE SET
               fingerprint = excluded.fingerprint,
               version_label = excluded.version_label,
               snapshot_json = excluded.snapshot_json,
               proto_text = excluded.proto_text,
               updated_at = excluded.updated_at",
            params![source, fingerprint, version_label, snapshot_json, proto_text, ts],
        );
    }

    pub fn record_api_change_event(
        &self,
        source: &str,
        severity: &str,
        change_kind: &str,
        target_path: &str,
        summary: &str,
        old_value: &str,
        new_value: &str,
        acknowledged: bool,
    ) -> String {
        let id = format!("apichg_{}", &Uuid::new_v4().simple().to_string()[..12]);
        let ts = now_epoch();
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let _ = conn.execute(
            "INSERT INTO api_change_events
             (id, source, severity, change_kind, target_path, summary, old_value, new_value, detected_at, acknowledged)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                id,
                source,
                severity,
                change_kind,
                target_path,
                summary,
                old_value,
                new_value,
                ts,
                if acknowledged { 1i64 } else { 0i64 },
            ],
        );
        id
    }

    pub fn list_api_change_events(&self, limit: usize, only_unread: bool) -> Vec<ApiChangeEventRow> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let sql = if only_unread {
            "SELECT id, source, severity, change_kind, target_path, summary, old_value, new_value, detected_at, acknowledged
             FROM api_change_events WHERE acknowledged = 0 ORDER BY detected_at DESC, rowid DESC LIMIT ?1"
        } else {
            "SELECT id, source, severity, change_kind, target_path, summary, old_value, new_value, detected_at, acknowledged
             FROM api_change_events ORDER BY detected_at DESC, rowid DESC LIMIT ?1"
        };
        let Ok(mut stmt) = conn.prepare(sql) else {
            return Vec::new();
        };
        stmt.query_map(params![limit.clamp(1, 500) as i64], |r| {
            Ok(ApiChangeEventRow {
                id: r.get(0)?,
                source: r.get(1)?,
                severity: r.get(2)?,
                change_kind: r.get(3)?,
                target_path: r.get(4)?,
                summary: r.get(5)?,
                old_value: r.get(6)?,
                new_value: r.get(7)?,
                detected_at: r.get(8)?,
                acknowledged: r.get::<_, i64>(9)? != 0,
            })
        })
        .map(|rows| rows.filter_map(Result::ok).collect())
        .unwrap_or_default()
    }

    pub fn count_unread_api_changes(&self) -> (usize, usize) {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let total: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM api_change_events WHERE acknowledged = 0",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let breaking: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM api_change_events WHERE acknowledged = 0 AND severity = 'BREAKING'",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);
        (total.max(0) as usize, breaking.max(0) as usize)
    }

    pub fn acknowledge_api_changes(&self, event_id: Option<&str>) -> usize {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        match event_id.map(str::trim).filter(|s| !s.is_empty()) {
            Some(id) => conn
                .execute(
                    "UPDATE api_change_events SET acknowledged = 1 WHERE id = ?1 AND acknowledged = 0",
                    params![id],
                )
                .unwrap_or(0),
            None => conn
                .execute("UPDATE api_change_events SET acknowledged = 1 WHERE acknowledged = 0", [])
                .unwrap_or(0),
        }
    }

    pub fn upsert_party_friend(&self, friend_code: &str, nickname: &str) -> Result<Value, String> {
        let norm_code: String = friend_code
            .trim()
            .to_uppercase()
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
            .collect();
        let distinct: std::collections::HashSet<char> = norm_code
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect();
        if norm_code.len() < 12 || distinct.len() < 4 {
            return Err("Friend code must be at least 12 characters with sufficient entropy.".into());
        }
        let clean_nick: String = nickname
            .trim()
            .chars()
            .filter(|c| !c.is_control() && *c != '<' && *c != '>')
            .take(32)
            .collect();
        let nick_final = if clean_nick.is_empty() {
            "Wingman".to_string()
        } else {
            clean_nick
        };
        let ts = now_epoch();
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let _ = conn.execute(
            "INSERT INTO party_friends (friend_code, nickname, last_callsign, last_ship, last_zone, last_seen_at, added_at)
             VALUES (?1, ?2, '', '', '', 0, ?3)
             ON CONFLICT(friend_code) DO UPDATE SET nickname = excluded.nickname",
            params![norm_code, nick_final, ts],
        );
        Ok(json!({
            "friend_code": norm_code,
            "nickname": nick_final,
            "added_at": ts,
        }))
    }

    pub fn update_party_friend_presence(
        &self,
        friend_code_or_callsign: &str,
        callsign: &str,
        ship: &str,
        zone: &str,
    ) {
        let key = friend_code_or_callsign.trim();
        let cs = callsign.trim();
        if key.is_empty() && cs.is_empty() {
            return;
        }
        let ts = now_epoch();
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let _ = conn.execute(
            "UPDATE party_friends
             SET last_callsign = CASE WHEN ?2 != '' THEN ?2 ELSE last_callsign END,
                 last_ship = CASE WHEN ?3 != '' THEN ?3 ELSE last_ship END,
                 last_zone = CASE WHEN ?4 != '' THEN ?4 ELSE last_zone END,
                 last_seen_at = ?5
             WHERE friend_code = ?1 OR (last_callsign != '' AND UPPER(last_callsign) = UPPER(?2))",
            params![key.to_uppercase(), cs, ship.trim(), zone.trim(), ts],
        );
    }

    pub fn list_party_friends(&self) -> Vec<Value> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let Ok(mut stmt) = conn.prepare(
            "SELECT friend_code, nickname, last_callsign, last_ship, last_zone, last_seen_at, added_at
             FROM party_friends ORDER BY last_seen_at DESC, added_at DESC LIMIT 64",
        ) else {
            return Vec::new();
        };
        stmt.query_map([], |r| {
            Ok(json!({
                "friend_code": r.get::<_, String>(0)?,
                "nickname": r.get::<_, String>(1)?,
                "last_callsign": r.get::<_, String>(2)?,
                "last_ship": r.get::<_, String>(3)?,
                "last_zone": r.get::<_, String>(4)?,
                "last_seen_at": r.get::<_, f64>(5)?,
                "added_at": r.get::<_, f64>(6)?,
            }))
        })
        .map(|rows| rows.filter_map(Result::ok).collect())
        .unwrap_or_default()
    }

    pub fn remove_party_friend(&self, friend_code: &str) -> bool {
        let norm: String = friend_code
            .trim()
            .to_uppercase()
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
            .collect();
        if norm.is_empty() {
            return false;
        }
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.execute("DELETE FROM party_friends WHERE friend_code = ?1", params![norm])
            .unwrap_or(0)
            > 0
    }

    pub fn upsert_universe_locations(&self, rows: &[UniverseLocationRow]) -> usize {
        if rows.is_empty() {
            return 0;
        }
        let ts = now_epoch();
        let mut conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let Ok(tx) = conn.transaction() else {
            return 0;
        };
        let mut count = 0usize;
        {
            let Ok(mut stmt) = tx.prepare(
                "INSERT INTO universe_locations
                 (loc_key, name, aliases, kind, star_system, parent_body, orbit_anchor,
                  has_quantum_marker, has_refinery, has_tdd, has_clinic, has_ship_rental,
                  has_cargo_deck, is_armistice, is_nqa, pad_sizes, faction_or_owner,
                  summary, source, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20)
                 ON CONFLICT(loc_key) DO UPDATE SET
                    name = CASE WHEN excluded.source = 'builtin' OR length(excluded.name) >= length(universe_locations.name) THEN excluded.name ELSE universe_locations.name END,
                    aliases = CASE WHEN universe_locations.aliases = '' THEN excluded.aliases
                                   WHEN excluded.aliases = '' THEN universe_locations.aliases
                                   WHEN instr(universe_locations.aliases, excluded.aliases) > 0 THEN universe_locations.aliases
                                   ELSE universe_locations.aliases || ', ' || excluded.aliases END,
                    kind = CASE WHEN universe_locations.source = 'builtin' AND excluded.source != 'builtin' THEN universe_locations.kind ELSE excluded.kind END,
                    star_system = CASE WHEN excluded.star_system != '' THEN excluded.star_system ELSE universe_locations.star_system END,
                    parent_body = CASE WHEN excluded.parent_body != '' THEN excluded.parent_body ELSE universe_locations.parent_body END,
                    orbit_anchor = CASE WHEN excluded.orbit_anchor != '' THEN excluded.orbit_anchor ELSE universe_locations.orbit_anchor END,
                    has_quantum_marker = max(universe_locations.has_quantum_marker, excluded.has_quantum_marker),
                    has_refinery = max(universe_locations.has_refinery, excluded.has_refinery),
                    has_tdd = max(universe_locations.has_tdd, excluded.has_tdd),
                    has_clinic = max(universe_locations.has_clinic, excluded.has_clinic),
                    has_ship_rental = max(universe_locations.has_ship_rental, excluded.has_ship_rental),
                    has_cargo_deck = max(universe_locations.has_cargo_deck, excluded.has_cargo_deck),
                    is_armistice = max(universe_locations.is_armistice, excluded.is_armistice),
                    is_nqa = max(universe_locations.is_nqa, excluded.is_nqa),
                    pad_sizes = CASE WHEN excluded.pad_sizes != '' THEN excluded.pad_sizes ELSE universe_locations.pad_sizes END,
                    faction_or_owner = CASE WHEN excluded.faction_or_owner != '' THEN excluded.faction_or_owner ELSE universe_locations.faction_or_owner END,
                    summary = CASE WHEN universe_locations.source = 'builtin' AND length(universe_locations.summary) > length(excluded.summary) THEN universe_locations.summary
                                   WHEN excluded.summary != '' THEN excluded.summary
                                   ELSE universe_locations.summary END,
                    source = CASE WHEN excluded.source = 'uex_2.0' THEN 'uex_2.0' ELSE universe_locations.source END,
                    updated_at = excluded.updated_at",
            ) else {
                return 0;
            };
            for r in rows {
                let effective_ts = if r.updated_at > 0.0 { r.updated_at } else { ts };
                if stmt
                    .execute(params![
                        r.loc_key,
                        r.name,
                        r.aliases,
                        r.kind,
                        r.star_system,
                        r.parent_body,
                        r.orbit_anchor,
                        if r.has_quantum_marker { 1i64 } else { 0i64 },
                        if r.has_refinery { 1i64 } else { 0i64 },
                        if r.has_tdd { 1i64 } else { 0i64 },
                        if r.has_clinic { 1i64 } else { 0i64 },
                        if r.has_ship_rental { 1i64 } else { 0i64 },
                        if r.has_cargo_deck { 1i64 } else { 0i64 },
                        if r.is_armistice { 1i64 } else { 0i64 },
                        if r.is_nqa { 1i64 } else { 0i64 },
                        r.pad_sizes,
                        r.faction_or_owner,
                        r.summary,
                        r.source,
                        effective_ts,
                    ])
                    .is_ok()
                {
                    count += 1;
                }
            }
        }
        let _ = tx.commit();
        count
    }

    pub fn count_universe_locations(&self) -> usize {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.query_row("SELECT COUNT(*) FROM universe_locations", [], |r| r.get::<_, i64>(0))
            .unwrap_or(0)
            .max(0) as usize
    }

    pub fn list_universe_locations(&self, system_filter: Option<&str>) -> Vec<UniverseLocationRow> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let sys_trim = system_filter.map(str::trim).filter(|s| !s.is_empty());
        let map_row = |r: &rusqlite::Row<'_>| -> rusqlite::Result<UniverseLocationRow> {
            Ok(UniverseLocationRow {
                loc_key: r.get(0)?,
                name: r.get(1)?,
                aliases: r.get(2)?,
                kind: r.get(3)?,
                star_system: r.get(4)?,
                parent_body: r.get(5)?,
                orbit_anchor: r.get(6)?,
                has_quantum_marker: r.get::<_, i64>(7)? != 0,
                has_refinery: r.get::<_, i64>(8)? != 0,
                has_tdd: r.get::<_, i64>(9)? != 0,
                has_clinic: r.get::<_, i64>(10)? != 0,
                has_ship_rental: r.get::<_, i64>(11)? != 0,
                has_cargo_deck: r.get::<_, i64>(12)? != 0,
                is_armistice: r.get::<_, i64>(13)? != 0,
                is_nqa: r.get::<_, i64>(14)? != 0,
                pad_sizes: r.get(15)?,
                faction_or_owner: r.get(16)?,
                summary: r.get(17)?,
                source: r.get(18)?,
                updated_at: r.get(19)?,
            })
        };
        if let Some(sys) = sys_trim {
            let Ok(mut stmt) = conn.prepare(
                "SELECT loc_key, name, aliases, kind, star_system, parent_body, orbit_anchor,
                        has_quantum_marker, has_refinery, has_tdd, has_clinic, has_ship_rental,
                        has_cargo_deck, is_armistice, is_nqa, pad_sizes, faction_or_owner,
                        summary, source, updated_at
                 FROM universe_locations WHERE LOWER(star_system) = LOWER(?1)
                 ORDER BY name ASC LIMIT 2000",
            ) else {
                return Vec::new();
            };
            stmt.query_map(params![sys], map_row)
                .map(|rows| rows.filter_map(Result::ok).collect())
                .unwrap_or_default()
        } else {
            let Ok(mut stmt) = conn.prepare(
                "SELECT loc_key, name, aliases, kind, star_system, parent_body, orbit_anchor,
                        has_quantum_marker, has_refinery, has_tdd, has_clinic, has_ship_rental,
                        has_cargo_deck, is_armistice, is_nqa, pad_sizes, faction_or_owner,
                        summary, source, updated_at
                 FROM universe_locations
                 ORDER BY name ASC LIMIT 2000",
            ) else {
                return Vec::new();
            };
            stmt.query_map([], map_row)
                .map(|rows| rows.filter_map(Result::ok).collect())
                .unwrap_or_default()
        }
    }

    pub fn upsert_universe_vehicles(&self, rows: &[UniverseVehicleRow]) -> usize {
        if rows.is_empty() {
            return 0;
        }
        let ts = now_epoch();
        let mut conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let Ok(tx) = conn.transaction() else {
            return 0;
        };
        let mut count = 0usize;
        {
            let Ok(mut stmt) = tx.prepare(
                "INSERT INTO universe_vehicles
                 (vehicle_key, name, manufacturer, role, size_class, pad_size_num,
                  length_m, beam_m, height_m, cargo_scu, crew_min, crew_max,
                  is_ground_vehicle, production_status, pledge_usd, auec_price, source, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)
                 ON CONFLICT(vehicle_key) DO UPDATE SET
                    name = CASE WHEN excluded.name != '' THEN excluded.name ELSE universe_vehicles.name END,
                    manufacturer = CASE WHEN excluded.manufacturer != '' THEN excluded.manufacturer ELSE universe_vehicles.manufacturer END,
                    role = CASE WHEN excluded.role != '' THEN excluded.role ELSE universe_vehicles.role END,
                    size_class = CASE WHEN excluded.size_class != '' THEN excluded.size_class ELSE universe_vehicles.size_class END,
                    pad_size_num = CASE WHEN excluded.pad_size_num > 0 OR excluded.is_ground_vehicle = 1 THEN excluded.pad_size_num ELSE universe_vehicles.pad_size_num END,
                    length_m = CASE WHEN excluded.length_m > 0.1 THEN excluded.length_m ELSE universe_vehicles.length_m END,
                    beam_m = CASE WHEN excluded.beam_m > 0.1 THEN excluded.beam_m ELSE universe_vehicles.beam_m END,
                    height_m = CASE WHEN excluded.height_m > 0.1 THEN excluded.height_m ELSE universe_vehicles.height_m END,
                    cargo_scu = CASE WHEN excluded.cargo_scu > 0 OR universe_vehicles.cargo_scu = 0 THEN excluded.cargo_scu ELSE universe_vehicles.cargo_scu END,
                    crew_min = CASE WHEN excluded.crew_min > 0 THEN excluded.crew_min ELSE universe_vehicles.crew_min END,
                    crew_max = CASE WHEN excluded.crew_max > 0 THEN excluded.crew_max ELSE universe_vehicles.crew_max END,
                    is_ground_vehicle = max(universe_vehicles.is_ground_vehicle, excluded.is_ground_vehicle),
                    production_status = CASE WHEN excluded.production_status != '' THEN excluded.production_status ELSE universe_vehicles.production_status END,
                    pledge_usd = CASE WHEN excluded.pledge_usd > 0.0 THEN excluded.pledge_usd ELSE universe_vehicles.pledge_usd END,
                    auec_price = CASE WHEN excluded.auec_price > 0 THEN excluded.auec_price ELSE universe_vehicles.auec_price END,
                    source = excluded.source,
                    updated_at = excluded.updated_at",
            ) else {
                return 0;
            };
            for v in rows {
                let effective_ts = if v.updated_at > 0.0 { v.updated_at } else { ts };
                if stmt
                    .execute(params![
                        v.vehicle_key,
                        v.name,
                        v.manufacturer,
                        v.role,
                        v.size_class,
                        v.pad_size_num,
                        v.length_m,
                        v.beam_m,
                        v.height_m,
                        v.cargo_scu,
                        v.crew_min,
                        v.crew_max,
                        if v.is_ground_vehicle { 1i64 } else { 0i64 },
                        v.production_status,
                        v.pledge_usd,
                        v.auec_price,
                        v.source,
                        effective_ts,
                    ])
                    .is_ok()
                {
                    count += 1;
                }
            }
        }
        let _ = tx.commit();
        count
    }

    pub fn list_universe_vehicles(&self) -> Vec<UniverseVehicleRow> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let Ok(mut stmt) = conn.prepare(
            "SELECT vehicle_key, name, manufacturer, role, size_class, pad_size_num,
                    length_m, beam_m, height_m, cargo_scu, crew_min, crew_max,
                    is_ground_vehicle, production_status, pledge_usd, auec_price, source, updated_at
             FROM universe_vehicles ORDER BY name ASC LIMIT 1000",
        ) else {
            return Vec::new();
        };
        stmt.query_map([], |r| {
            Ok(UniverseVehicleRow {
                vehicle_key: r.get(0)?,
                name: r.get(1)?,
                manufacturer: r.get(2)?,
                role: r.get(3)?,
                size_class: r.get(4)?,
                pad_size_num: r.get(5)?,
                length_m: r.get(6)?,
                beam_m: r.get(7)?,
                height_m: r.get(8)?,
                cargo_scu: r.get(9)?,
                crew_min: r.get(10)?,
                crew_max: r.get(11)?,
                is_ground_vehicle: r.get::<_, i64>(12)? != 0,
                production_status: r.get(13)?,
                pledge_usd: r.get(14)?,
                auec_price: r.get(15)?,
                source: r.get(16)?,
                updated_at: r.get(17)?,
            })
        })
        .map(|rows| rows.filter_map(Result::ok).collect())
        .unwrap_or_default()
    }
}

pub fn parse_markdown_api_sections(md: &str) -> Vec<Value> {
    let mut sections = Vec::new();
    let mut cur_heading = "Overview".to_string();
    let mut cur_lines: Vec<String> = Vec::new();

    for line in md.lines() {
        if line.starts_with("## ") || line.starts_with("### ") {
            if !cur_lines.is_empty() {
                sections.push(json!({
                    "heading": cur_heading,
                    "body": cur_lines.join("\n").trim(),
                }));
                cur_lines.clear();
            }
            cur_heading = line.trim_start_matches('#').trim().to_string();
        } else {
            cur_lines.push(line.to_string());
        }
    }
    if !cur_lines.is_empty() {
        sections.push(json!({
            "heading": cur_heading,
            "body": cur_lines.join("\n").trim(),
        }));
    }
    sections
}
