//! Star Citizen Economy Price Database (Live UEX Corp 2.0 + Pilot Observations)
//! & Voice-First Interactive Multi-Leg Trade Route Planner.

use crate::rag::store::{
    econ_location_match_score, normalize_econ_key, EconomyPriceRow, EconomyTerminalRow,
    MemoryStore, TradePlanRecord,
};
use crate::telemetry::tactical::estimate_qt_travel_minutes;
use chrono::DateTime;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

fn now_epoch() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

pub fn format_age_and_date(epoch: f64, now: f64) -> (String, String, &'static str) {
    if epoch <= 1_000_000.0 {
        return (
            "offline curated baseline (no live UEX timestamp)".to_string(),
            "Offline Seed".to_string(),
            "unknown",
        );
    }
    let diff = (now - epoch).max(0.0);
    let age = if diff < 90.0 {
        "just now".to_string()
    } else if diff < 3600.0 {
        format!("{} min ago", (diff / 60.0).round().max(1.0) as i64)
    } else if diff < 86_400.0 {
        format!("{:.1} hr ago", diff / 3600.0)
    } else {
        format!("{:.1} days ago", diff / 86_400.0)
    };
    let date_str = DateTime::from_timestamp(epoch as i64, 0)
        .map(|dt| dt.format("%b %d, %Y %H:%M UTC").to_string())
        .unwrap_or_else(|| "Unknown Date".to_string());
    let tier = if diff < 3600.0 {
        "fresh"
    } else if diff < 21_600.0 {
        "aging"
    } else if diff < 86_400.0 {
        "stale"
    } else {
        "very_stale"
    };
    (age, date_str, tier)
}

fn is_illegal_commodity_name(name: &str) -> bool {
    let low = name.to_lowercase();
    [
        "maze",
        "slam",
        "widow",
        "neon",
        "altruciatoxin",
        "e'tam",
        "etam",
        "weevil",
        "mala",
        "glow",
        "vice",
        "compboard",
    ]
    .iter()
    .any(|k| low.contains(k))
}

fn infer_terminal_risk(terminal_name: &str, location_kind: &str, is_nqa: bool, sys: &str) -> &'static str {
    let low = terminal_name.to_lowercase();
    if sys.eq_ignore_ascii_case("Pyro")
        || is_nqa
        || low.contains("brio")
        || low.contains("reclamation")
        || low.contains("rappel")
        || low.contains("pickers")
        || low.contains("picker's")
    {
        return if sys.eq_ignore_ascii_case("Pyro") || is_nqa || low.contains("brio") || low.contains("reclamation") {
            "High"
        } else {
            "Medium"
        };
    }
    if low.contains("grim")
        || low.contains("maker")
        || low.contains("dunboro")
        || low.contains("weeping")
        || low.contains("samson")
        || low.contains("devlin")
    {
        return "Medium";
    }
    if location_kind == "city"
        || location_kind == "station"
        || [
            "shubin",
            "smo-",
            "hdms-",
            "arccorp mining",
            "rayari",
            "hickes",
            "deakins",
            "gallete",
            "terra mills",
            "loveridge",
            "kudre",
        ]
        .iter()
        .any(|k| low.contains(k))
    {
        return "Low";
    }
    if location_kind == "outpost" {
        return "Medium";
    }
    "Low"
}

fn risk_rank(r: &str) -> i32 {
    match r.trim().to_lowercase().as_str() {
        "low" | "safe" => 1,
        "medium" | "med" => 2,
        "high" | "extreme" | "any" => 3,
        _ => 2,
    }
}

struct CuratedSeedPair {
    commodity: &'static str,
    buy_terminal: &'static str,
    buy_planet: &'static str,
    buy_kind: &'static str,
    sell_terminal: &'static str,
    sell_planet: &'static str,
    sell_kind: &'static str,
    buy_auec_scu: f64,
    sell_auec_scu: f64,
    risk: &'static str,
}

const CURATED_SEEDS: &[CuratedSeedPair] = &[
    CuratedSeedPair {
        commodity: "Gold",
        buy_terminal: "SMO-18",
        buy_planet: "MicroTech",
        buy_kind: "outpost",
        sell_terminal: "TDD Area 18",
        sell_planet: "ArcCorp",
        sell_kind: "city",
        buy_auec_scu: 6350.0,
        sell_auec_scu: 7980.0,
        risk: "Medium",
    },
    CuratedSeedPair {
        commodity: "Gold",
        buy_terminal: "Shubin Mining Facility SCD-1",
        buy_planet: "Crusader",
        buy_kind: "outpost",
        sell_terminal: "TDD New Babbage",
        sell_planet: "MicroTech",
        sell_kind: "city",
        buy_auec_scu: 6410.0,
        sell_auec_scu: 7850.0,
        risk: "Medium",
    },
    CuratedSeedPair {
        commodity: "Beryl",
        buy_terminal: "SMO-10",
        buy_planet: "MicroTech",
        buy_kind: "outpost",
        sell_terminal: "TDD Orison",
        sell_planet: "Crusader",
        sell_kind: "city",
        buy_auec_scu: 2250.0,
        sell_auec_scu: 2890.0,
        risk: "Low",
    },
    CuratedSeedPair {
        commodity: "Taranite",
        buy_terminal: "Rappel",
        buy_planet: "Hurston",
        buy_kind: "outpost",
        sell_terminal: "CBD Lorville",
        sell_planet: "Hurston",
        sell_kind: "city",
        buy_auec_scu: 8150.0,
        sell_auec_scu: 10320.0,
        risk: "Medium",
    },
    CuratedSeedPair {
        commodity: "Bexalite",
        buy_terminal: "HDMS-Bezdek",
        buy_planet: "Hurston",
        buy_kind: "outpost",
        sell_terminal: "TDD Area 18",
        sell_planet: "ArcCorp",
        sell_kind: "city",
        buy_auec_scu: 6900.0,
        sell_auec_scu: 8680.0,
        risk: "Medium",
    },
    CuratedSeedPair {
        commodity: "Laranite",
        buy_terminal: "ArcCorp Mining Area 045",
        buy_planet: "ArcCorp",
        buy_kind: "outpost",
        sell_terminal: "TDD Area 18",
        sell_planet: "ArcCorp",
        sell_kind: "city",
        buy_auec_scu: 2740.0,
        sell_auec_scu: 3480.0,
        risk: "Low",
    },
    CuratedSeedPair {
        commodity: "Recycled Material Composite",
        buy_terminal: "Picker's Field",
        buy_planet: "Hurston",
        buy_kind: "outpost",
        sell_terminal: "TDD Orison",
        sell_planet: "Crusader",
        sell_kind: "city",
        buy_auec_scu: 10800.0,
        sell_auec_scu: 13950.0,
        risk: "High",
    },
];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EffectivePriceView {
    pub commodity_name: String,
    pub terminal_name: String,
    pub star_system: String,
    pub planet: String,
    pub location_kind: String,
    pub is_nqa: bool,
    pub is_auto_load: bool,
    pub effective_price_buy: Option<f64>,
    pub effective_price_sell: Option<f64>,
    pub effective_source: String,
    pub effective_updated_at: f64,
    pub effective_age: String,
    pub effective_date: String,
    pub buy_source: String,
    pub buy_updated_at: f64,
    pub buy_age: String,
    pub sell_source: String,
    pub sell_updated_at: f64,
    pub sell_age: String,
    pub staleness: String,
    pub uex_price_buy: f64,
    pub uex_price_sell: f64,
    pub uex_scu_buy: f64,
    pub uex_scu_sell_stock: f64,
    pub uex_updated_at: f64,
    pub uex_age: String,
    pub uex_date: String,
    pub pilot_price_buy: Option<f64>,
    pub pilot_price_sell: Option<f64>,
    pub pilot_observed_at: Option<f64>,
    pub pilot_age: Option<String>,
    pub pilot_date: Option<String>,
    pub pilot_notes: String,
}

pub fn compute_effective_price(row: &EconomyPriceRow, now: f64) -> EffectivePriceView {
    let pilot_ts = row.pilot_observed_at.unwrap_or(0.0);
    let pilot_buy_wins = row
        .pilot_price_buy
        .map(|p| p > 0.0 && (pilot_ts >= row.uex_updated_at || row.uex_price_buy <= 0.0))
        .unwrap_or(false);
    let pilot_sell_wins = row
        .pilot_price_sell
        .map(|p| p > 0.0 && (pilot_ts >= row.uex_updated_at || row.uex_price_sell <= 0.0))
        .unwrap_or(false);

    let (eff_buy, buy_src, buy_ts) = if pilot_buy_wins {
        (row.pilot_price_buy, "pilot_observed".to_string(), pilot_ts)
    } else if row.uex_price_buy > 0.0 {
        let src = if row.uex_updated_at > 1_000_000.0 {
            "uex_crowdsource"
        } else {
            "curated_estimate"
        };
        (Some(row.uex_price_buy), src.to_string(), row.uex_updated_at)
    } else if let Some(pb) = row.pilot_price_buy.filter(|&p| p > 0.0) {
        (Some(pb), "pilot_observed".to_string(), pilot_ts)
    } else {
        (None, "none".to_string(), row.uex_updated_at)
    };

    let (eff_sell, sell_src, sell_ts) = if pilot_sell_wins {
        (row.pilot_price_sell, "pilot_observed".to_string(), pilot_ts)
    } else if row.uex_price_sell > 0.0 {
        let src = if row.uex_updated_at > 1_000_000.0 {
            "uex_crowdsource"
        } else {
            "curated_estimate"
        };
        (Some(row.uex_price_sell), src.to_string(), row.uex_updated_at)
    } else if let Some(ps) = row.pilot_price_sell.filter(|&p| p > 0.0) {
        (Some(ps), "pilot_observed".to_string(), pilot_ts)
    } else {
        (None, "none".to_string(), row.uex_updated_at)
    };

    let any_pilot_wins = pilot_buy_wins || pilot_sell_wins;
    let eff_src = if any_pilot_wins {
        "pilot_observed".to_string()
    } else if row.uex_updated_at > 1_000_000.0 {
        "uex_crowdsource".to_string()
    } else {
        "curated_estimate".to_string()
    };
    let eff_ts = if any_pilot_wins {
        pilot_ts
    } else {
        row.uex_updated_at
    };

    let (buy_age, _, _) = format_age_and_date(buy_ts, now);
    let (sell_age, _, _) = format_age_and_date(sell_ts, now);
    let (eff_age, eff_date, staleness) = format_age_and_date(eff_ts, now);
    let (uex_age, uex_date, _) = format_age_and_date(row.uex_updated_at, now);
    let (pilot_age, pilot_date) = if let Some(pts) = row.pilot_observed_at {
        let (pa, pd, _) = format_age_and_date(pts, now);
        (Some(pa), Some(pd))
    } else {
        (None, None)
    };

    EffectivePriceView {
        commodity_name: row.commodity_name.clone(),
        terminal_name: row.terminal_name.clone(),
        star_system: row.star_system.clone(),
        planet: row.planet.clone(),
        location_kind: row.location_kind.clone(),
        is_nqa: row.is_nqa,
        is_auto_load: row.is_auto_load,
        effective_price_buy: eff_buy,
        effective_price_sell: eff_sell,
        effective_source: eff_src,
        effective_updated_at: eff_ts,
        effective_age: eff_age,
        effective_date: eff_date,
        buy_source: buy_src,
        buy_updated_at: buy_ts,
        buy_age,
        sell_source: sell_src,
        sell_updated_at: sell_ts,
        sell_age,
        staleness: staleness.to_string(),
        uex_price_buy: row.uex_price_buy,
        uex_price_sell: row.uex_price_sell,
        uex_scu_buy: row.uex_scu_buy,
        uex_scu_sell_stock: row.uex_scu_sell_stock,
        uex_updated_at: row.uex_updated_at,
        uex_age,
        uex_date,
        pilot_price_buy: row.pilot_price_buy,
        pilot_price_sell: row.pilot_price_sell,
        pilot_observed_at: row.pilot_observed_at,
        pilot_age,
        pilot_date,
        pilot_notes: row.pilot_notes.clone(),
    }
}

pub fn format_auec_commas(n: i64) -> String {
    let neg = n < 0;
    let abs = n.abs().to_string();
    let mut rev = String::with_capacity(abs.len() + abs.len() / 3);
    for (idx, ch) in abs.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            rev.push(',');
        }
        rev.push(ch);
    }
    let digits: String = rev.chars().rev().collect();
    if neg {
        format!("-{digits}")
    } else {
        digits
    }
}

#[derive(Clone, Debug)]
pub struct TradeRouteParams {
    pub ship_name: String,
    pub cargo_scu: i64,
    pub budget_auec: i64,
    pub starting_location: String,
    pub drive_size: String,
    pub system_filter: String,
    pub allow_illegal: bool,
    pub max_risk: String,
    pub commodity_preference: String,
    pub num_legs: usize,
}

impl Default for TradeRouteParams {
    fn default() -> Self {
        Self {
            ship_name: "Cargo Ship".into(),
            cargo_scu: 96,
            budget_auec: 500_000,
            starting_location: "Crusader".into(),
            drive_size: "S2".into(),
            system_filter: String::new(),
            allow_illegal: false,
            max_risk: "Medium".into(),
            commodity_preference: String::new(),
            num_legs: 2,
        }
    }
}

#[derive(Default)]
pub struct UexTradeAdvisor {
    sync_lock: Mutex<f64>,
}

impl UexTradeAdvisor {
    fn seed_curated_if_empty(&self, store: &MemoryStore) {
        let stats = store.economy_stats();
        if stats["price_row_count"].as_i64().unwrap_or(0) > 0 {
            return;
        }
        let mut rows = Vec::new();
        for s in CURATED_SEEDS {
            rows.push(EconomyPriceRow {
                commodity_key: normalize_econ_key(s.commodity),
                terminal_key: normalize_econ_key(s.buy_terminal),
                commodity_name: s.commodity.to_string(),
                terminal_name: s.buy_terminal.to_string(),
                terminal_id: 0,
                star_system: "Stanton".to_string(),
                planet: s.buy_planet.to_string(),
                location_kind: s.buy_kind.to_string(),
                is_nqa: s.risk == "High",
                is_auto_load: true,
                container_sizes: "1,2,4,8,16,24,32".to_string(),
                uex_price_buy: s.buy_auec_scu,
                uex_price_sell: 0.0,
                uex_scu_buy: 250.0,
                uex_scu_sell_stock: 0.0,
                uex_updated_at: 0.0,
                uex_synced_at: 0.0,
                pilot_price_buy: None,
                pilot_price_sell: None,
                pilot_scu_available: None,
                pilot_observed_at: None,
                pilot_notes: String::new(),
            });
            rows.push(EconomyPriceRow {
                commodity_key: normalize_econ_key(s.commodity),
                terminal_key: normalize_econ_key(s.sell_terminal),
                commodity_name: s.commodity.to_string(),
                terminal_name: s.sell_terminal.to_string(),
                terminal_id: 0,
                star_system: "Stanton".to_string(),
                planet: s.sell_planet.to_string(),
                location_kind: s.sell_kind.to_string(),
                is_nqa: false,
                is_auto_load: true,
                container_sizes: "1,2,4,8,16,24,32".to_string(),
                uex_price_buy: 0.0,
                uex_price_sell: s.sell_auec_scu,
                uex_scu_buy: 0.0,
                uex_scu_sell_stock: 800.0,
                uex_updated_at: 0.0,
                uex_synced_at: 0.0,
                pilot_price_buy: None,
                pilot_price_sell: None,
                pilot_scu_available: None,
                pilot_observed_at: None,
                pilot_notes: String::new(),
            });
        }
        let _ = store.bulk_upsert_uex_prices(&rows);
    }

    pub async fn sync_uex_to_store(
        &self,
        http: &reqwest::Client,
        store: &MemoryStore,
        force: bool,
    ) -> Value {
        let now = now_epoch();
        let stats_before = store.economy_stats();
        let last_sync = stats_before["last_uex_sync_at"].as_f64().unwrap_or(0.0);
        let row_count = stats_before["price_row_count"].as_i64().unwrap_or(0);
        if !force && row_count > 100 && (now - last_sync) < 900.0 {
            return json!({
                "ok": true,
                "synced_now": false,
                "reason": "fresh_cache",
                "stats": stats_before,
            });
        }
        {
            let mut g = self.sync_lock.lock().unwrap_or_else(|e| e.into_inner());
            if !force && *g > 0.0 && (now - *g) < 30.0 && row_count > 100 {
                return json!({
                    "ok": true,
                    "synced_now": false,
                    "reason": "recent_attempt",
                    "stats": stats_before,
                });
            }
            *g = now;
        }

        let term_fut = http
            .get("https://api.uexcorp.space/2.0/terminals")
            .header("User-Agent", "AETHER-SC/0.7")
            .timeout(std::time::Duration::from_secs(12))
            .send();
        let price_fut = http
            .get("https://api.uexcorp.space/2.0/commodities_prices_all")
            .header("User-Agent", "AETHER-SC/0.7")
            .timeout(std::time::Duration::from_secs(14))
            .send();

        let (term_res, price_res) = tokio::join!(term_fut, price_fut);

        let mut term_map: HashMap<i64, EconomyTerminalRow> = HashMap::new();
        let mut terminals_vec: Vec<EconomyTerminalRow> = Vec::new();
        if let Ok(resp) = term_res {
            if resp.status().is_success() {
                if let Ok(body) = resp.json::<Value>().await {
                    if let Some(arr) = body["data"].as_array() {
                        for item in arr {
                            let tid = item["id"].as_i64().unwrap_or(0);
                            if tid <= 0 {
                                continue;
                            }
                            let is_player_owned = item["is_player_owned"].as_i64().unwrap_or(0) != 0;
                            if is_player_owned {
                                continue;
                            }
                            let name = item["name"].as_str().unwrap_or("").trim().to_string();
                            if name.is_empty() {
                                continue;
                            }
                            let city = item["city_name"].as_str().unwrap_or("").trim().to_string();
                            let station = item["space_station_name"]
                                .as_str()
                                .unwrap_or("")
                                .trim()
                                .to_string();
                            let outpost =
                                item["outpost_name"].as_str().unwrap_or("").trim().to_string();
                            let orbit =
                                item["orbit_name"].as_str().unwrap_or("").trim().to_string();
                            let low = name.to_lowercase();
                            let lkind = if !city.is_empty() || low.contains("tdd") || low.contains("cbd") {
                                "city"
                            } else if !station.is_empty()
                                || !orbit.is_empty()
                                || low.contains("station")
                                || low.contains("admin")
                                || low.contains("grim")
                                || low.contains("seraphim")
                                || low.contains("everus")
                                || low.contains("tressler")
                                || low.contains("baijini")
                                || low.contains("checkmate")
                                || low.contains("orbituary")
                                || low.contains("ruin")
                            {
                                "station"
                            } else {
                                "outpost"
                            };
                            let trow = EconomyTerminalRow {
                                terminal_id: tid,
                                name,
                                display_name: item["displayname"]
                                    .as_str()
                                    .unwrap_or("")
                                    .trim()
                                    .to_string(),
                                nickname: item["nickname"].as_str().unwrap_or("").trim().to_string(),
                                star_system: item["star_system_name"]
                                    .as_str()
                                    .unwrap_or("Stanton")
                                    .trim()
                                    .to_string(),
                                planet: item["planet_name"].as_str().unwrap_or("").trim().to_string(),
                                moon: item["moon_name"].as_str().unwrap_or("").trim().to_string(),
                                city,
                                space_station: station,
                                outpost,
                                location_kind: lkind.to_string(),
                                is_nqa: item["is_nqa"].as_i64().unwrap_or(0) != 0,
                                is_auto_load: item["is_auto_load"].as_i64().unwrap_or(1) != 0,
                                has_freight_elevator: item["has_freight_elevator"]
                                    .as_i64()
                                    .unwrap_or(1)
                                    != 0,
                                max_container_size: item["max_container_size"].as_i64().unwrap_or(32),
                                is_player_owned: false,
                                updated_at: item["date_modified"].as_f64().unwrap_or(now),
                            };
                            term_map.insert(tid, trow.clone());
                            terminals_vec.push(trow);
                        }
                    }
                }
            }
        }
        let up_terms = store.bulk_upsert_uex_terminals(&terminals_vec);

        let mut price_rows: Vec<EconomyPriceRow> = Vec::new();
        let mut live_prices_ok = false;
        if let Ok(resp) = price_res {
            if resp.status().is_success() {
                if let Ok(body) = resp.json::<Value>().await {
                    if let Some(arr) = body["data"].as_array() {
                        live_prices_ok = true;
                        for item in arr {
                            let cname = item["commodity_name"]
                                .as_str()
                                .unwrap_or("")
                                .trim()
                                .to_string();
                            let tname = item["terminal_name"]
                                .as_str()
                                .unwrap_or("")
                                .trim()
                                .to_string();
                            if cname.is_empty() || tname.is_empty() {
                                continue;
                            }
                            let pb = item["price_buy"].as_f64().unwrap_or(0.0);
                            let ps = item["price_sell"].as_f64().unwrap_or(0.0);
                            if pb <= 0.0 && ps <= 0.0 {
                                continue;
                            }
                            let tid = item["id_terminal"].as_i64().unwrap_or(0);
                            let tmeta = term_map.get(&tid);
                            let (sys, planet, lkind, is_nqa, is_auto_load) = if let Some(m) = tmeta {
                                (
                                    if m.star_system.is_empty() {
                                        "Stanton".to_string()
                                    } else {
                                        m.star_system.clone()
                                    },
                                    m.planet.clone(),
                                    m.location_kind.clone(),
                                    m.is_nqa,
                                    m.is_auto_load,
                                )
                            } else {
                                let tlow = tname.to_lowercase();
                                let kind = if tlow.contains("tdd") || tlow.contains("cbd") {
                                    "city"
                                } else if tlow.contains("admin") || tlow.contains("station") {
                                    "station"
                                } else {
                                    "outpost"
                                };
                                (
                                    "Stanton".to_string(),
                                    String::new(),
                                    kind.to_string(),
                                    is_illegal_commodity_name(&cname),
                                    true,
                                )
                            };
                            price_rows.push(EconomyPriceRow {
                                commodity_key: normalize_econ_key(&cname),
                                terminal_key: normalize_econ_key(&tname),
                                commodity_name: cname,
                                terminal_name: tname,
                                terminal_id: tid,
                                star_system: sys,
                                planet,
                                location_kind: lkind,
                                is_nqa,
                                is_auto_load,
                                container_sizes: item["container_sizes"]
                                    .as_str()
                                    .unwrap_or("")
                                    .to_string(),
                                uex_price_buy: pb,
                                uex_price_sell: ps,
                                uex_scu_buy: item["scu_buy"].as_f64().unwrap_or(0.0),
                                uex_scu_sell_stock: item["scu_sell_stock"].as_f64().unwrap_or(0.0),
                                uex_updated_at: item["date_modified"].as_f64().unwrap_or(0.0),
                                uex_synced_at: now,
                                pilot_price_buy: None,
                                pilot_price_sell: None,
                                pilot_scu_available: None,
                                pilot_observed_at: None,
                                pilot_notes: String::new(),
                            });
                        }
                    }
                }
            }
        }
        let up_prices = store.bulk_upsert_uex_prices(&price_rows);
        if !live_prices_ok {
            self.seed_curated_if_empty(store);
        }

        let stats_after = store.economy_stats();
        json!({
            "ok": true,
            "synced_now": live_prices_ok,
            "upserted_terminals": up_terms,
            "upserted_prices": up_prices,
            "stats": stats_after,
        })
    }

    pub async fn lookup_price(
        &self,
        http: &reqwest::Client,
        store: &MemoryStore,
        commodity: &str,
        location: &str,
    ) -> Value {
        let stats = store.economy_stats();
        if stats["price_row_count"].as_i64().unwrap_or(0) == 0 {
            let _ = self.sync_uex_to_store(http, store, false).await;
        }
        let now = now_epoch();
        let mut rows = store.query_economy_prices(commodity, location, 8);
        let fallback_all = if rows.is_empty() && !location.trim().is_empty() {
            rows = store.query_economy_prices(commodity, "", 8);
            !rows.is_empty()
        } else {
            false
        };

        let views: Vec<EffectivePriceView> = rows
            .iter()
            .map(|r| compute_effective_price(r, now))
            .collect();

        let voice_summary = if views.is_empty() {
            if location.trim().is_empty() {
                format!(
                    "I don't have any recorded pricing for {} in my local economy database yet. Try asking me to log what the terminal shows when you arrive.",
                    commodity.trim()
                )
            } else {
                format!(
                    "I have no price record for {} at {} in my local economy database yet.",
                    commodity.trim(),
                    location.trim()
                )
            }
        } else {
            let top = &views[0];
            let src_label = match top.effective_source.as_str() {
                "pilot_observed" => "your own pilot-logged terminal check",
                "uex_crowdsource" => "the last crowdsourced UEX report",
                _ => "an offline curated baseline estimate",
            };
            let mut price_parts = Vec::new();
            if let Some(pb) = top.effective_price_buy {
                price_parts.push(format!("buy for {:.0} aUEC/SCU", pb));
            }
            if let Some(ps) = top.effective_price_sell {
                price_parts.push(format!("sell for {:.0} aUEC/SCU", ps));
            }
            let prices_txt = if price_parts.is_empty() {
                "no active buy/sell quote".to_string()
            } else {
                price_parts.join(" / ")
            };
            let planet_note = if top.planet.is_empty() {
                String::new()
            } else {
                format!(" ({})", top.planet)
            };
            let caveat = if top.effective_source == "pilot_observed" {
                format!(
                    "According to {src_label} from {} ({}), {} at {}{} shows {}.",
                    top.effective_age,
                    top.effective_date,
                    top.commodity_name,
                    top.terminal_name,
                    planet_note,
                    prices_txt
                )
            } else {
                format!(
                    "I can't be 100% certain since live terminals shift fast, but according to {src_label} updated {} ({}), {} at {}{} shows {}. Let me know what the kiosk reads if it changed.",
                    top.effective_age,
                    top.effective_date,
                    top.commodity_name,
                    top.terminal_name,
                    planet_note,
                    prices_txt
                )
            };
            if fallback_all && !location.trim().is_empty() {
                format!(
                    "No exact match for {}; closest market is {}. {}",
                    location.trim(),
                    top.terminal_name,
                    caveat
                )
            } else {
                caveat
            }
        };

        json!({
            "ok": true,
            "commodity_query": commodity,
            "location_query": location,
            "location_fallback_used": fallback_all,
            "matches": views,
            "voice_summary": voice_summary,
            "stats": store.economy_stats(),
        })
    }

    pub async fn build_trade_routes(
        &self,
        http: &reqwest::Client,
        store: &MemoryStore,
        params: TradeRouteParams,
    ) -> Value {
        let stats = store.economy_stats();
        if stats["price_row_count"].as_i64().unwrap_or(0) < 20 {
            let _ = self.sync_uex_to_store(http, store, false).await;
        }
        let now = now_epoch();
        let scu_cap = params.cargo_scu.clamp(1, 4608);
        let start_budget = params.budget_auec.max(10_000);
        let legs_wanted = params.num_legs.clamp(1, 3);
        let max_risk_rank = risk_rank(&params.max_risk);

        let all_rows = store.list_economy_prices_for_routing(
            &params.system_filter,
            params.allow_illegal,
            &params.commodity_preference,
        );

        let mut by_comm: HashMap<String, Vec<(EconomyPriceRow, EffectivePriceView)>> =
            HashMap::new();
        for row in all_rows {
            if !params.allow_illegal && (row.is_nqa || is_illegal_commodity_name(&row.commodity_name)) {
                continue;
            }
            let view = compute_effective_price(&row, now);
            by_comm
                .entry(row.commodity_key.clone())
                .or_default()
                .push((row, view));
        }

        #[derive(Clone)]
        struct CandidateHop {
            commodity_name: String,
            buy_terminal: String,
            buy_planet: String,
            buy_system: String,
            buy_kind: String,
            buy_price: f64,
            buy_source: String,
            buy_age: String,
            buy_updated_at: f64,
            buy_scu_cap: i64,
            sell_terminal: String,
            sell_planet: String,
            sell_system: String,
            sell_kind: String,
            sell_price: f64,
            sell_source: String,
            sell_age: String,
            sell_updated_at: f64,
            risk: String,
        }

        let mut hops: Vec<CandidateHop> = Vec::new();
        for (_ck, list) in by_comm {
            let mut buys: Vec<&(EconomyPriceRow, EffectivePriceView)> = list
                .iter()
                .filter(|(r, v)| {
                    v.effective_price_buy.map(|p| p >= 50.0).unwrap_or(false)
                        && (r.uex_scu_buy <= 0.0 || r.uex_scu_buy >= 4.0)
                })
                .collect();
            let mut sells: Vec<&(EconomyPriceRow, EffectivePriceView)> = list
                .iter()
                .filter(|(_r, v)| v.effective_price_sell.map(|p| p >= 50.0).unwrap_or(false))
                .collect();

            buys.sort_by(|a, b| {
                a.1.effective_price_buy
                    .unwrap_or(1e12)
                    .partial_cmp(&b.1.effective_price_buy.unwrap_or(1e12))
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            sells.sort_by(|a, b| {
                b.1.effective_price_sell
                    .unwrap_or(0.0)
                    .partial_cmp(&a.1.effective_price_sell.unwrap_or(0.0))
                    .unwrap_or(std::cmp::Ordering::Equal)
            });

            for b in buys.iter().take(6) {
                let bp = b.1.effective_price_buy.unwrap_or(0.0);
                if bp <= 0.0 {
                    continue;
                }
                let b_risk = infer_terminal_risk(&b.0.terminal_name, &b.0.location_kind, b.0.is_nqa, &b.0.star_system);
                for s in sells.iter().take(6) {
                    if b.0.terminal_key == s.0.terminal_key {
                        continue;
                    }
                    let sp = s.1.effective_price_sell.unwrap_or(0.0);
                    if sp <= bp {
                        continue;
                    }
                    // Reject obvious outlier data-entry spikes on legal goods unless pilot observed
                    if !params.allow_illegal
                        && b.1.buy_source != "pilot_observed"
                        && s.1.sell_source != "pilot_observed"
                        && sp > bp * 3.8
                    {
                        continue;
                    }
                    let s_risk = infer_terminal_risk(&s.0.terminal_name, &s.0.location_kind, s.0.is_nqa, &s.0.star_system);
                    let leg_risk = if risk_rank(b_risk) >= risk_rank(s_risk) {
                        b_risk
                    } else {
                        s_risk
                    };
                    if risk_rank(leg_risk) > max_risk_rank {
                        continue;
                    }
                    let buy_stock = if b.0.uex_scu_buy >= 4.0 {
                        b.0.uex_scu_buy.floor() as i64
                    } else {
                        scu_cap
                    };
                    hops.push(CandidateHop {
                        commodity_name: b.0.commodity_name.clone(),
                        buy_terminal: b.0.terminal_name.clone(),
                        buy_planet: b.0.planet.clone(),
                        buy_system: b.0.star_system.clone(),
                        buy_kind: b.0.location_kind.clone(),
                        buy_price: bp,
                        buy_source: b.1.buy_source.clone(),
                        buy_age: b.1.buy_age.clone(),
                        buy_updated_at: b.1.buy_updated_at,
                        buy_scu_cap: buy_stock,
                        sell_terminal: s.0.terminal_name.clone(),
                        sell_planet: s.0.planet.clone(),
                        sell_system: s.0.star_system.clone(),
                        sell_kind: s.0.location_kind.clone(),
                        sell_price: sp,
                        sell_source: s.1.sell_source.clone(),
                        sell_age: s.1.sell_age.clone(),
                        sell_updated_at: s.1.sell_updated_at,
                        risk: leg_risk.to_string(),
                    });
                }
            }
        }

        let eval_hop = |hop: &CandidateHop, prev_loc: &str, avail_budget: i64| -> Option<(f64, Value)> {
            let afford = (avail_budget as f64 / hop.buy_price).floor() as i64;
            let load_scu = scu_cap.min(afford).min(hop.buy_scu_cap.max(1));
            if load_scu <= 0 {
                return None;
            }
            let invest = (load_scu as f64 * hop.buy_price).round() as i64;
            let revenue = (load_scu as f64 * hop.sell_price).round() as i64;
            let profit = revenue - invest;
            if profit <= 0 {
                return None;
            }
            let buy_loc = if hop.buy_planet.is_empty() {
                hop.buy_terminal.as_str()
            } else {
                hop.buy_planet.as_str()
            };
            let sell_loc = if hop.sell_planet.is_empty() {
                hop.sell_terminal.as_str()
            } else {
                hop.sell_planet.as_str()
            };
            let deadhead_min = if prev_loc.trim().is_empty() {
                0.0
            } else if !hop.buy_planet.is_empty()
                && econ_location_match_score(prev_loc, &[&hop.buy_planet, &hop.buy_terminal]) >= 55
            {
                0.8
            } else {
                estimate_qt_travel_minutes(prev_loc, buy_loc, &params.drive_size)
            };
            let qt_min = estimate_qt_travel_minutes(buy_loc, sell_loc, &params.drive_size);
            let buy_turn = match hop.buy_kind.as_str() {
                "city" => 8.0,
                "station" => 3.5,
                _ => 5.0,
            };
            let sell_turn = match hop.sell_kind.as_str() {
                "city" => 9.0,
                "station" => 3.5,
                _ => 4.5,
            };
            let load_min = (load_scu as f64 / 64.0).clamp(0.6, 5.5);
            let total_min = ((deadhead_min + buy_turn + qt_min + sell_turn + load_min) * 10.0).round() / 10.0;
            let auec_hr = ((profit as f64 / total_min.max(1.0)) * 60.0).round() as i64;

            let freshness_mult = {
                let oldest = if hop.buy_updated_at > 1_000_000.0 && hop.sell_updated_at > 1_000_000.0 {
                    hop.buy_updated_at.min(hop.sell_updated_at)
                } else {
                    0.0
                };
                let age_sec = if oldest > 1_000_000.0 {
                    (now - oldest).max(0.0)
                } else {
                    1e9
                };
                let pilot_bonus = if hop.buy_source == "pilot_observed" || hop.sell_source == "pilot_observed" {
                    1.08
                } else {
                    1.0
                };
                let decay = if age_sec < 3600.0 {
                    1.0
                } else if age_sec < 21_600.0 {
                    0.96
                } else if age_sec < 86_400.0 {
                    0.88
                } else if oldest > 1_000_000.0 {
                    0.75
                } else {
                    0.70
                };
                decay * pilot_bonus
            };
            let score = (auec_hr as f64) * freshness_mult;

            Some((
                score,
                json!({
                    "commodity": hop.commodity_name,
                    "buy_terminal": hop.buy_terminal,
                    "buy_planet": hop.buy_planet,
                    "buy_system": hop.buy_system,
                    "buy_price_auec": hop.buy_price.round() as i64,
                    "buy_source": hop.buy_source,
                    "buy_age": hop.buy_age,
                    "sell_terminal": hop.sell_terminal,
                    "sell_planet": hop.sell_planet,
                    "sell_system": hop.sell_system,
                    "sell_price_auec": hop.sell_price.round() as i64,
                    "sell_source": hop.sell_source,
                    "sell_age": hop.sell_age,
                    "scu_to_buy": load_scu,
                    "investment_auec": invest,
                    "revenue_auec": revenue,
                    "est_profit_auec": profit,
                    "profit_per_scu": (hop.sell_price - hop.buy_price).round() as i64,
                    "est_minutes": total_min,
                    "est_auec_per_hour": auec_hr,
                    "risk": hop.risk,
                    "leg_status": "PENDING",
                }),
            ))
        };

        // Score top Leg-1 candidates
        let mut leg1_pool: Vec<(f64, usize, Value)> = hops
            .iter()
            .enumerate()
            .filter_map(|(idx, h)| {
                eval_hop(h, &params.starting_location, start_budget)
                    .map(|(sc, val)| (sc, idx, val))
            })
            .collect();
        leg1_pool.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));

        // Deduplicate Leg-1 by (commodity, buy_terminal, sell_terminal)
        let mut top_plans: Vec<(f64, Value)> = Vec::new();
        for (sc1, idx1, mut v1) in leg1_pool.into_iter().take(12) {
            v1["leg_number"] = json!(1);
            let mut legs = vec![v1.clone()];
            let mut total_profit = v1["est_profit_auec"].as_i64().unwrap_or(0);
            let mut total_min = v1["est_minutes"].as_f64().unwrap_or(15.0);
            let mut total_score = sc1;
            let mut cur_budget = start_budget + total_profit;
            let mut cur_loc = {
                let sp = hops[idx1].sell_planet.clone();
                if sp.is_empty() {
                    hops[idx1].sell_terminal.clone()
                } else {
                    sp
                }
            };
            let mut used_indices = vec![idx1];

            for step_num in 2..=legs_wanted {
                let mut best_next: Option<(f64, usize, Value)> = None;
                for (j, h) in hops.iter().enumerate() {
                    if used_indices.contains(&j) {
                        continue;
                    }
                    if let Some((sc, mut v)) = eval_hop(h, &cur_loc, cur_budget) {
                        // Prefer variety in commodity or location while maximizing return/hr
                        let same_comm = hops[idx1].commodity_name == h.commodity_name;
                        let adj_sc = if same_comm { sc * 0.92 } else { sc };
                        v["leg_number"] = json!(step_num);
                        if best_next.as_ref().map(|b| adj_sc > b.0).unwrap_or(true) {
                            best_next = Some((adj_sc, j, v));
                        }
                    }
                }
                if let Some((sc_n, idx_n, val_n)) = best_next {
                    let p_n = val_n["est_profit_auec"].as_i64().unwrap_or(0);
                    let m_n = val_n["est_minutes"].as_f64().unwrap_or(15.0);
                    total_profit += p_n;
                    total_min += m_n;
                    total_score += sc_n;
                    cur_budget += p_n;
                    cur_loc = if hops[idx_n].sell_planet.is_empty() {
                        hops[idx_n].sell_terminal.clone()
                    } else {
                        hops[idx_n].sell_planet.clone()
                    };
                    used_indices.push(idx_n);
                    legs.push(val_n);
                }
            }

            let session_hr = ((total_profit as f64 / total_min.max(1.0)) * 60.0).round() as i64;
            let title = if legs.len() == 1 {
                format!(
                    "{}: {} -> {}",
                    legs[0]["commodity"].as_str().unwrap_or("Cargo"),
                    legs[0]["buy_terminal"].as_str().unwrap_or("Origin"),
                    legs[0]["sell_terminal"].as_str().unwrap_or("Destination"),
                )
            } else {
                let names: Vec<&str> = legs
                    .iter()
                    .filter_map(|l| l["commodity"].as_str())
                    .collect();
                format!("{}-Leg Loop ({})", legs.len(), names.join(" -> "))
            };
            top_plans.push((
                total_score / (legs.len() as f64),
                json!({
                    "title": title,
                    "num_legs": legs.len(),
                    "legs": legs,
                    "est_total_profit_auec": total_profit,
                    "est_total_minutes": (total_min * 10.0).round() / 10.0,
                    "est_auec_per_hour": session_hr,
                    "est_auec_per_hour_formatted": format!("{} aUEC/hr", format_auec_commas(session_hr)),
                }),
            ));
        }

        top_plans.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        let plans: Vec<Value> = top_plans.into_iter().take(3).map(|x| x.1).collect();

        // Also expose flat legacy `routes` array from Leg 1 of top plans for backward compatibility
        let flat_routes: Vec<Value> = plans
            .iter()
            .filter_map(|p| p["legs"].as_array().and_then(|a| a.first()).cloned())
            .map(|l| {
                json!({
                    "commodity": l["commodity"],
                    "buy_at": l["buy_terminal"],
                    "sell_at": l["sell_terminal"],
                    "scu_loaded": l["scu_to_buy"],
                    "investment_auec": l["investment_auec"],
                    "estimated_profit_auec": l["est_profit_auec"],
                    "profit_per_scu": l["profit_per_scu"],
                    "est_auec_per_hour": l["est_auec_per_hour"],
                    "est_minutes": l["est_minutes"],
                    "buy_age": l["buy_age"],
                    "sell_age": l["sell_age"],
                    "risk": l["risk"],
                    "source": format!("{}/{}", l["buy_source"].as_str().unwrap_or("uex"), l["sell_source"].as_str().unwrap_or("uex")),
                })
            })
            .collect();

        let stats_now = store.economy_stats();
        json!({
            "ok": true,
            "ship_name": params.ship_name,
            "cargo_scu": scu_cap,
            "budget_auec": start_budget,
            "starting_location": params.starting_location,
            "drive_size": params.drive_size,
            "live_uex_connected": stats_now["newest_uex_report_at"].as_f64().unwrap_or(0.0) > 1_000_000.0,
            "plans": plans,
            "routes": flat_routes,
            "stats": stats_now,
        })
    }

    pub async fn recommend_routes_with_store(
        &self,
        http: &reqwest::Client,
        store: &MemoryStore,
        cargo_scu: i64,
        budget_auec: i64,
        commodity_filter: &str,
        include_high_risk: bool,
    ) -> Value {
        self.build_trade_routes(
            http,
            store,
            TradeRouteParams {
                cargo_scu,
                budget_auec,
                commodity_preference: commodity_filter.to_string(),
                allow_illegal: include_high_risk,
                max_risk: if include_high_risk { "High".into() } else { "Medium".into() },
                num_legs: 1,
                ..Default::default()
            },
        )
        .await
    }

    pub async fn recommend_routes(
        &self,
        http: &reqwest::Client,
        cargo_scu: i64,
        budget_auec: i64,
        commodity_filter: &str,
        include_high_risk: bool,
    ) -> Value {
        if let Ok(mem_store) = MemoryStore::open(":memory:") {
            return self
                .recommend_routes_with_store(
                    http,
                    &mem_store,
                    cargo_scu,
                    budget_auec,
                    commodity_filter,
                    include_high_risk,
                )
                .await;
        }
        json!({"ok": false, "cargo_scu": cargo_scu, "budget_auec": budget_auec, "routes": []})
    }

    #[allow(clippy::too_many_arguments)]
    pub fn record_trade_execution_and_advance_plan(
        &self,
        store: &MemoryStore,
        commodity: &str,
        terminal: &str,
        planet: &str,
        action_kind: &str,
        price_buy: Option<f64>,
        price_sell: Option<f64>,
        scu: f64,
        notes: &str,
    ) -> Result<Value, String> {
        let obs = store.record_economy_observation(
            commodity,
            terminal,
            planet,
            action_kind,
            price_buy,
            price_sell,
            scu,
            notes,
        )?;
        let canon_comm = obs["commodity_name"].as_str().unwrap_or(commodity).to_string();
        let canon_term = obs["terminal_name"].as_str().unwrap_or(terminal).to_string();
        let act_norm = obs["action_kind"].as_str().unwrap_or("OBSERVE").to_string();
        let eff_scu = scu.max(0.0);

        let mut plan_update = Value::Null;
        if let Some(mut plan) = store.get_active_trade_plan() {
            if plan.status == "ACTIVE" && matches!(act_norm.as_str(), "BUY" | "SELL") {
                let mut legs: Vec<Value> =
                    serde_json::from_str(&plan.legs_json).unwrap_or_else(|_| Vec::new());
                let cur_idx = (plan.current_leg_index.max(0) as usize).min(legs.len());
                if cur_idx < legs.len() {
                    let leg = &mut legs[cur_idx];
                    let leg_comm = leg["commodity"].as_str().unwrap_or("").to_lowercase();
                    let matches_comm = leg_comm.is_empty()
                        || leg_comm.contains(&canon_comm.to_lowercase())
                        || canon_comm.to_lowercase().contains(&leg_comm);
                    if matches_comm {
                        if act_norm == "BUY" {
                            leg["leg_status"] = json!("BOUGHT");
                            if let Some(pb) = obs["price_buy"].as_f64() {
                                leg["actual_buy_price"] = json!(pb.round() as i64);
                            }
                            let used_scu = if eff_scu > 0.0 {
                                eff_scu.round() as i64
                            } else {
                                leg["scu_to_buy"].as_i64().unwrap_or(0)
                            };
                            leg["actual_scu"] = json!(used_scu);
                            let outlay = obs["total_auec"].as_i64().unwrap_or(0);
                            if outlay > 0 {
                                store.add_pilot_log_entry(
                                    "trade",
                                    &format!("Bought {} SCU {} @ {}", used_scu, canon_comm, canon_term),
                                    -outlay,
                                    used_scu as f64,
                                    &canon_term,
                                );
                            }
                        } else if act_norm == "SELL" {
                            leg["leg_status"] = json!("SOLD");
                            let sp = obs["price_sell"]
                                .as_f64()
                                .unwrap_or_else(|| leg["sell_price_auec"].as_f64().unwrap_or(0.0));
                            leg["actual_sell_price"] = json!(sp.round() as i64);
                            let bp = leg["actual_buy_price"]
                                .as_f64()
                                .or_else(|| leg["buy_price_auec"].as_f64())
                                .unwrap_or(0.0);
                            let used_scu = if eff_scu > 0.0 {
                                eff_scu
                            } else {
                                leg["actual_scu"]
                                    .as_f64()
                                    .or_else(|| leg["scu_to_buy"].as_f64())
                                    .unwrap_or(0.0)
                            };
                            let net_profit = if bp > 0.0 {
                                ((sp - bp) * used_scu).round() as i64
                            } else {
                                (sp * used_scu).round() as i64
                            };
                            leg["realized_profit_auec"] = json!(net_profit);
                            plan.realized_profit_auec += net_profit;
                            store.add_pilot_log_entry(
                                "trade",
                                &format!(
                                    "Sold {:.0} SCU {} @ {} (net {:+} aUEC)",
                                    used_scu, canon_comm, canon_term, net_profit
                                ),
                                net_profit,
                                used_scu,
                                &canon_term,
                            );
                            plan.current_leg_index += 1;
                            if (plan.current_leg_index as usize) >= legs.len() {
                                plan.status = "COMPLETED".to_string();
                            }
                        }
                        plan.legs_json =
                            serde_json::to_string(&legs).unwrap_or_else(|_| "[]".into());
                        plan.updated_at = now_epoch();
                        plan_update = store.upsert_trade_plan(&plan);
                    }
                }
            }
        }

        Ok(json!({
            "ok": true,
            "observation": obs,
            "trade_plan": plan_update,
        }))
    }

    pub fn build_prompt_summary(&self, store: &MemoryStore) -> String {
        let now = now_epoch();
        let stats = store.economy_stats();
        let terms = stats["terminal_count"].as_i64().unwrap_or(0);
        let prices = stats["price_row_count"].as_i64().unwrap_or(0);
        let pilot_ovs = stats["pilot_override_count"].as_i64().unwrap_or(0);
        let newest_uex = stats["newest_uex_report_at"].as_f64().unwrap_or(0.0);
        let (uex_age, uex_date, _) = format_age_and_date(newest_uex, now);

        let mut lines = vec![format!(
            "Local Economy DB: {prices} price quotes across {terms} terminals | Latest UEX report: {uex_age} ({uex_date}) | Pilot-verified overrides: {pilot_ovs}."
        )];

        if let Some(plan) = store.get_active_trade_plan() {
            let legs: Vec<Value> = serde_json::from_str(&plan.legs_json).unwrap_or_default();
            if plan.status == "PLANNING" {
                let ship_txt = if plan.ship_name.trim().is_empty() {
                    "unset".to_string()
                } else {
                    plan.ship_name.trim().to_string()
                };
                let scu_txt = if plan.cargo_scu > 0 {
                    format!("{} SCU", plan.cargo_scu)
                } else {
                    "unset".to_string()
                };
                let budget_txt = if plan.budget_auec > 0 {
                    format!("{} aUEC", format_auec_commas(plan.budget_auec))
                } else {
                    "unset".to_string()
                };
                let start_txt = if plan.starting_location.trim().is_empty() {
                    "unset".to_string()
                } else {
                    plan.starting_location.trim().to_string()
                };
                lines.push(format!(
                    "ACTIVE TRADE PLAN STATE: PLANNING (id={} | Ship: {} | Cargo: {} | Budget: {} | Start: {}). Ask only for unset pilot preferences concisely (do NOT invent placeholder values), then generate and activate the trade plan.",
                    plan.id, ship_txt, scu_txt, budget_txt, start_txt
                ));
            } else {
                let idx = (plan.current_leg_index.max(0) as usize).min(legs.len());
                lines.push(format!(
                    "ACTIVE TRADE PLAN: '{}' [{}] | Ship: {} ({} SCU) | Budget: {} aUEC | Est Total: {:+} aUEC in ~{:.0}m (~{} aUEC/hr) | Realized: {:+} aUEC | Progress: Leg {}/{}",
                    plan.title,
                    plan.status,
                    plan.ship_name,
                    plan.cargo_scu,
                    format_auec_commas(plan.budget_auec),
                    plan.est_total_profit_auec,
                    plan.est_total_minutes,
                    format_auec_commas(plan.est_auec_per_hour),
                    plan.realized_profit_auec,
                    (idx + 1).min(legs.len().max(1)),
                    legs.len()
                ));
                for (i, l) in legs.iter().enumerate() {
                    lines.push(format!(
                        "  Leg {} [{}]: Buy {} SCU {} @ {} ({} aUEC/SCU, {}, {}) -> Sell @ {} ({} aUEC/SCU, {}, {}) | Est {:+} aUEC in ~{:.0}m ({} aUEC/hr)",
                        i + 1,
                        l["leg_status"].as_str().unwrap_or("PENDING"),
                        l["scu_to_buy"].as_i64().unwrap_or(0),
                        l["commodity"].as_str().unwrap_or("Cargo"),
                        l["buy_terminal"].as_str().unwrap_or("Buy"),
                        l["buy_price_auec"].as_i64().unwrap_or(0),
                        l["buy_source"].as_str().unwrap_or("uex"),
                        l["buy_age"].as_str().unwrap_or("?"),
                        l["sell_terminal"].as_str().unwrap_or("Sell"),
                        l["sell_price_auec"].as_i64().unwrap_or(0),
                        l["sell_source"].as_str().unwrap_or("uex"),
                        l["sell_age"].as_str().unwrap_or("?"),
                        l["est_profit_auec"].as_i64().unwrap_or(0),
                        l["est_minutes"].as_f64().unwrap_or(15.0),
                        l["est_auec_per_hour"].as_i64().unwrap_or(0),
                    ));
                }
            }
        } else {
            lines.push("Active Trade Plan: None yet.".to_string());
        }

        lines.join("\n")
    }
}

pub fn create_planning_record(
    ship_name: &str,
    cargo_scu: i64,
    budget_auec: i64,
    starting_location: &str,
    system_filter: &str,
    allow_illegal: bool,
    max_risk: &str,
    commodity_preference: &str,
    num_legs: i64,
) -> TradePlanRecord {
    let now = now_epoch();
    TradePlanRecord {
        id: format!("tp_{}", &Uuid::new_v4().simple().to_string()[..10]),
        status: "PLANNING".to_string(),
        title: "Interactive Trade Session (Gathering Preferences)".to_string(),
        ship_name: ship_name.to_string(),
        cargo_scu: cargo_scu.clamp(0, 4608),
        budget_auec: budget_auec.max(0),
        starting_location: starting_location.to_string(),
        system_filter: system_filter.to_string(),
        allow_illegal,
        max_risk: if max_risk.trim().is_empty() {
            "Medium".to_string()
        } else {
            max_risk.to_string()
        },
        commodity_preference: commodity_preference.to_string(),
        num_legs: num_legs.clamp(1, 3),
        legs_json: "[]".to_string(),
        current_leg_index: 0,
        est_total_profit_auec: 0,
        est_total_minutes: 0.0,
        est_auec_per_hour: 0,
        realized_profit_auec: 0,
        created_at: now,
        updated_at: now,
    }
}
