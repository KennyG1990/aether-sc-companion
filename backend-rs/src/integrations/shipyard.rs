//! Star Citizen Ship Viewer, Component Library & Loadout Upgrade Engine.
//! Sources live Star Citizen 4.10+ data from the open `scunpacked` REST API
//! (`api.star-citizen.wiki/api/v2`, with embedded UEX 2.0 store prices),
//! cached in SQLite (`24h` TTL) with a complete curated offline seed fallback.

use crate::rag::store::MemoryStore;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Mutex,
};
use std::time::{SystemTime, UNIX_EPOCH};

const SCW_BASE: &str = "https://api.star-citizen.wiki/api/v2";
const CACHE_TTL_SECS: f64 = 86_400.0;

fn now_epoch() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ShopListing {
    pub terminal_id: i64,
    pub terminal_name: String,
    pub location_name: String,
    pub planet: String,
    pub system: String,
    pub price_auec: i64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ComponentStats {
    pub burst_dps: f64,
    pub sustained_dps: f64,
    pub alpha_damage: f64,
    pub rpm: f64,
    pub projectile_speed: f64,
    pub range_m: f64,
    pub ammo_capacity: i64,
    pub shield_hp: f64,
    pub shield_regen: f64,
    pub downed_delay_s: f64,
    pub qt_speed_mms: f64,
    pub qt_spool_s: f64,
    pub qt_fuel_scu_gm: f64,
    pub travel_10gm_s: f64,
    pub power_gen: i64,
    pub cooling_gen: i64,
    #[serde(default)]
    pub missile_damage: f64,
    #[serde(default)]
    pub missile_signal: String,
    #[serde(default)]
    pub missile_lock_s: f64,
    #[serde(default)]
    pub mining_power: f64,
    #[serde(default)]
    pub mining_range_m: f64,
    #[serde(default)]
    pub mining_resistance_mod: f64,
    #[serde(default)]
    pub mining_instability_mod: f64,
    #[serde(default)]
    pub power_draw: f64,
    #[serde(default)]
    pub em_sig: f64,
    #[serde(default)]
    pub ir_sig: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ShipComponent {
    pub uuid: String,
    pub slug: String,
    pub name: String,
    pub category: String,
    pub sub_type: String,
    pub size: i64,
    pub grade: String,
    pub class_name: String,
    pub manufacturer: String,
    pub stats: ComponentStats,
    pub shops: Vec<ShopListing>,
    pub lowest_price_auec: i64,
}

fn default_min_size() -> i64 {
    1
}

pub fn is_exact_size_category(cat: &str) -> bool {
    matches!(
        cat.trim().to_lowercase().as_str(),
        "quantumdrive" | "shield" | "powerplant" | "cooler" | "jumpdrive" | "radar"
    )
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ShipHardpointSlot {
    pub group_id: String,
    pub label: String,
    pub category: String,
    pub count: usize,
    #[serde(default = "default_min_size")]
    pub min_size: i64,
    pub max_size: i64,
    #[serde(default)]
    pub exact_size_only: bool,
    pub anchor_3d: [f32; 3],
    pub callout_side: String,
    pub stock_item: Option<ShipComponent>,
    #[serde(default)]
    pub installed_item: Option<ShipComponent>,
    #[serde(default)]
    pub has_custom_installed: bool,
    #[serde(default)]
    pub has_planned_swap: bool,
    pub equipped_item: Option<ShipComponent>,
    pub modified: bool,
    pub best_upgrade: Option<ShipComponent>,
    pub local_upgrade: Option<ShipComponent>,
    pub upgrade_note: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ShipAggregateStats {
    pub total_burst_dps: f64,
    #[serde(default)]
    pub total_sustained_dps: f64,
    #[serde(default)]
    pub total_alpha_damage: f64,
    #[serde(default)]
    pub missile_damage_total: f64,
    pub shield_hp: f64,
    pub shield_regen: f64,
    pub qt_speed_mms: f64,
    pub qt_10gm_s: f64,
    #[serde(default)]
    pub qt_max_range_gm: f64,
    pub power_gen: i64,
    pub cooling_gen: i64,
    #[serde(default)]
    pub power_draw_est: f64,
    #[serde(default)]
    pub em_signature: f64,
    #[serde(default)]
    pub ir_signature: f64,
    #[serde(default)]
    pub pip_speeds: Vec<i64>,
    #[serde(default)]
    pub pip_mismatch_warning: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ShipSpec {
    pub slug: String,
    pub name: String,
    pub class_name: String,
    pub manufacturer: String,
    pub role: String,
    pub chassis_archetype: String,
    pub dimensions: [f32; 3],
    pub hull_hp: f64,
    pub scm_mps: f64,
    pub nav_max_mps: f64,
    pub cargo_scu: f64,
    pub crew_max: i64,
    #[serde(default)]
    pub pitch_deg_s: f64,
    #[serde(default)]
    pub yaw_deg_s: f64,
    #[serde(default)]
    pub roll_deg_s: f64,
    #[serde(default)]
    pub h2_fuel_capacity: f64,
    #[serde(default)]
    pub qt_fuel_capacity: f64,
    #[serde(default)]
    pub qt_base_range_m: f64,
    #[serde(default)]
    pub base_ir: f64,
    #[serde(default)]
    pub base_em: f64,
    pub source: String,
    pub slot_groups: Vec<ShipHardpointSlot>,
    pub base_totals: ShipAggregateStats,
    #[serde(default)]
    pub installed_totals: ShipAggregateStats,
    pub current_totals: ShipAggregateStats,
    pub modified_slots: usize,
    #[serde(default)]
    pub installed_slots: usize,
    #[serde(default)]
    pub planned_slots: usize,
    #[serde(default)]
    pub saved_hangar_ships: Vec<Value>,
    #[serde(default)]
    pub owned_hangar_ships: Vec<Value>,
    #[serde(default)]
    pub hangar_status: Option<Value>,
    #[serde(default)]
    pub hardpoint_envelope: String,
    #[serde(default)]
    pub parse_schema_ver: u32,
    #[serde(default)]
    pub all_ships_catalog: Vec<Value>,
    pub available_ships: Vec<String>,
}

pub const SHIP_PARSE_SCHEMA_VER: u32 = 2;

pub struct ShipyardCatalog {
    components: Mutex<Vec<ShipComponent>>,
    ships: Mutex<HashMap<String, ShipSpec>>,
    vehicle_index: Mutex<Vec<Value>>,
    last_live_sync: Mutex<f64>,
    last_index_sync: Mutex<f64>,
    live_synced: AtomicBool,
}

impl Default for ShipyardCatalog {
    fn default() -> Self {
        Self::new()
    }
}

impl ShipyardCatalog {
    pub fn new() -> Self {
        let components = seed_curated_components();
        let ships = seed_curated_ships(&components);
        let fallback_idx: Vec<Value> = ships
            .values()
            .map(|s| json!({"slug": s.slug, "name": s.name, "class_name": s.class_name, "manufacturer": s.manufacturer, "role": s.role, "size_class": 3}))
            .collect();
        Self {
            components: Mutex::new(components),
            ships: Mutex::new(ships),
            vehicle_index: Mutex::new(fallback_idx),
            last_live_sync: Mutex::new(0.0),
            last_index_sync: Mutex::new(0.0),
            live_synced: AtomicBool::new(false),
        }
    }

    pub fn load_from_sqlite(&self, store: &MemoryStore) {
        let (rows, newest) = store.load_cached_components();
        if !rows.is_empty() {
            let mut parsed_live: Vec<ShipComponent> = Vec::new();
            let mut live_keys: HashSet<String> = HashSet::new();
            let mut merged: HashMap<String, ShipComponent> = HashMap::new();
            for raw in rows {
                if let Ok(c) = serde_json::from_str::<ShipComponent>(&raw) {
                    if !c.uuid.starts_with("seed-") {
                        live_keys.insert(canonical_comp_key(&c.category, c.size, &c.name));
                    }
                    parsed_live.push(c);
                }
            }
            for c in parsed_live {
                if c.uuid.starts_with("seed-") && live_keys.contains(&canonical_comp_key(&c.category, c.size, &c.name)) {
                    continue;
                }
                merged.insert(c.uuid.clone(), c);
            }
            for c in seed_curated_components() {
                let ck = canonical_comp_key(&c.category, c.size, &c.name);
                if !live_keys.contains(&ck) {
                    merged.entry(c.uuid.clone()).or_insert(c);
                }
            }
            let mut list: Vec<ShipComponent> = merged.into_values().collect();
            list.sort_by(|a, b| a.category.cmp(&b.category).then(a.size.cmp(&b.size)).then(a.name.cmp(&b.name)));
            *self.components.lock().unwrap_or_else(|e| e.into_inner()) = list;
            *self.last_live_sync.lock().unwrap_or_else(|e| e.into_inner()) = newest;
            if now_epoch() - newest < CACHE_TTL_SECS {
                self.live_synced.store(true, Ordering::Relaxed);
            }
        }
        let cached_specs: Vec<ShipSpec> = store
            .list_cached_ships()
            .into_iter()
            .filter_map(|(slug, _, _)| store.load_cached_ship(&slug))
            .filter_map(|(raw, _)| serde_json::from_str::<ShipSpec>(&raw).ok())
            .filter(|sp| sp.parse_schema_ver >= SHIP_PARSE_SCHEMA_VER)
            .collect();
        if !cached_specs.is_empty() {
            let mut s_map = self.ships.lock().unwrap_or_else(|e| e.into_inner());
            for spec in cached_specs {
                s_map.insert(spec.slug.clone(), spec);
            }
        }
        let (v_idx, v_ts) = store.list_vehicle_index();
        if !v_idx.is_empty() {
            *self.vehicle_index.lock().unwrap_or_else(|e| e.into_inner()) = v_idx;
            *self.last_index_sync.lock().unwrap_or_else(|e| e.into_inner()) = v_ts;
        }
    }

    pub fn vehicle_index_count(&self) -> usize {
        self.vehicle_index.lock().unwrap_or_else(|e| e.into_inner()).len()
    }

    pub async fn ensure_vehicle_index_synced(&self, http: &reqwest::Client, store: &MemoryStore) -> Value {
        let age = now_epoch() - *self.last_index_sync.lock().unwrap_or_else(|e| e.into_inner());
        let cur_cnt = self.vehicle_index_count();
        if age < CACHE_TTL_SECS && cur_cnt >= 100 {
            return json!({"ok": true, "source": "sqlite_cache", "count": cur_cnt});
        }
        self.sync_vehicle_index(http, store).await
    }

    pub async fn sync_vehicle_index(&self, http: &reqwest::Client, store: &MemoryStore) -> Value {
        let first_url = format!("{SCW_BASE}/vehicles?page[number]=1&page[size]=50");
        let Ok(r1) = http
            .get(&first_url)
            .header("User-Agent", "AETHER-SC-Companion/0.6.0")
            .timeout(std::time::Duration::from_secs(9))
            .send()
            .await
        else {
            return json!({"ok": false, "count": self.vehicle_index_count()});
        };
        if !r1.status().is_success() {
            return json!({"ok": false, "count": self.vehicle_index_count()});
        }
        let Ok(v1) = r1.json::<Value>().await else {
            return json!({"ok": false, "count": self.vehicle_index_count()});
        };
        let last_page = v1["meta"]["last_page"].as_u64().unwrap_or(1).clamp(1, 15);
        let mut all_pages = vec![v1];
        if last_page > 1 {
            let futs = (2..=last_page).map(|pg| {
                let u = format!("{SCW_BASE}/vehicles?page[number]={pg}&page[size]=50");
                async move {
                    let resp = http
                        .get(&u)
                        .header("User-Agent", "AETHER-SC-Companion/0.6.0")
                        .timeout(std::time::Duration::from_secs(9))
                        .send()
                        .await
                        .ok()?;
                    if !resp.status().is_success() {
                        return None;
                    }
                    resp.json::<Value>().await.ok()
                }
            });
            for res in futures_util::future::join_all(futs).await.into_iter().flatten() {
                all_pages.push(res);
            }
        }

        let mut by_slug: HashMap<String, (String, String, String, String, String, i64)> = HashMap::new();
        for pg in all_pages {
            for d in pg["data"].as_array().into_iter().flatten() {
                let Some(slug) = d["slug"].as_str().map(str::trim).filter(|s| !s.is_empty()) else {
                    continue;
                };
                let sl_low = slug.to_lowercase();
                if sl_low.contains("display") || d["is_power_suit"].as_bool() == Some(true) {
                    continue;
                }
                let Some(name) = d["name"].as_str().map(str::trim).filter(|s| !s.is_empty()) else {
                    continue;
                };
                let cls = d["class_name"].as_str().unwrap_or(slug).to_string();
                let mfg = d["manufacturer"]["name"].as_str().unwrap_or("RSI").to_string();
                let role = d["career"]
                    .as_str()
                    .or_else(|| d["role"].as_str())
                    .unwrap_or("Ship")
                    .to_string();
                let sz = d["size_class"].as_i64().unwrap_or(2);
                by_slug.insert(slug.to_string(), (slug.to_string(), name.to_string(), cls, mfg, role, sz));
            }
        }

        let rows: Vec<_> = by_slug.into_values().collect();
        if !rows.is_empty() {
            store.upsert_vehicle_index(&rows);
            let mut idx_json: Vec<Value> = rows
                .iter()
                .map(|(slug, name, cls, mfg, role, sz)| {
                    json!({"slug": slug, "name": name, "class_name": cls, "manufacturer": mfg, "role": role, "size_class": sz})
                })
                .collect();
            idx_json.sort_by(|a, b| a["name"].as_str().unwrap_or("").cmp(b["name"].as_str().unwrap_or("")));
            *self.vehicle_index.lock().unwrap_or_else(|e| e.into_inner()) = idx_json;
            *self.last_index_sync.lock().unwrap_or_else(|e| e.into_inner()) = now_epoch();
        }
        json!({"ok": true, "count": self.vehicle_index_count()})
    }

    pub fn component_count(&self) -> usize {
        self.components.lock().unwrap_or_else(|e| e.into_inner()).len()
    }

    pub fn is_live_synced(&self) -> bool {
        self.live_synced.load(Ordering::Relaxed)
    }

    pub async fn ensure_synced(&self, http: &reqwest::Client, store: &MemoryStore) -> Value {
        self.load_from_sqlite(store);
        let age = now_epoch() - *self.last_live_sync.lock().unwrap_or_else(|e| e.into_inner());
        if self.live_synced.load(Ordering::Relaxed) && age < CACHE_TTL_SECS && self.component_count() >= 150 {
            return json!({
                "ok": true,
                "source": "sqlite_cache",
                "count": self.component_count(),
                "live_synced": true,
            });
        }
        self.sync_live_components(http, store).await
    }

    pub async fn sync_live_components(&self, http: &reqwest::Client, store: &MemoryStore) -> Value {
        let categories = [
            "WeaponGun",
            "Shield",
            "QuantumDrive",
            "PowerPlant",
            "Cooler",
            "Missile",
            "MissileLauncher",
            "WeaponMining",
            "SalvageModifier",
            "JumpDrive",
            "Radar",
        ];
        let seeds = seed_curated_components();
        let seed_shop_by_key: HashMap<String, Vec<ShopListing>> = seeds
            .iter()
            .map(|c| (canonical_comp_key(&c.category, c.size, &c.name), c.shops.clone()))
            .collect();
        let mut live_map: HashMap<String, ShipComponent> = HashMap::new();
        let mut live_keys: HashSet<String> = HashSet::new();

        let futs = categories.iter().map(|&cat| {
            let url = format!("{SCW_BASE}/vehicle-items?filter[type]={cat}&page[size]=200");
            async move {
                let resp = http
                    .get(&url)
                    .header("User-Agent", "AETHER-SC-Companion/0.6.0")
                    .timeout(std::time::Duration::from_secs(10))
                    .send()
                    .await
                    .ok()?;
                if !resp.status().is_success() {
                    return None;
                }
                let body: Value = resp.json().await.ok()?;
                Some((cat, body))
            }
        });

        let mut live_fetched = 0usize;
        for (cat, body) in futures_util::future::join_all(futs).await.into_iter().flatten() {
            let Some(arr) = body["data"].as_array() else {
                continue;
            };
            for row in arr {
                if let Some(mut final_comp) = parse_scw_component(cat, row) {
                    let ck = canonical_comp_key(&final_comp.category, final_comp.size, &final_comp.name);
                    if final_comp.shops.is_empty() {
                        if let Some(fallback_shops) = seed_shop_by_key.get(&ck) {
                            final_comp.shops = fallback_shops.clone();
                            final_comp.lowest_price_auec = final_comp
                                .shops
                                .iter()
                                .map(|s| s.price_auec)
                                .filter(|&p| p > 0)
                                .min()
                                .unwrap_or(0);
                        }
                    }
                    live_keys.insert(ck);
                    live_map.insert(final_comp.uuid.clone(), final_comp);
                    live_fetched += 1;
                }
            }
        }

        // Only keep curated offline seed entries if no matching live scunpacked component was fetched
        for c in seeds {
            let ck = canonical_comp_key(&c.category, c.size, &c.name);
            if !live_keys.contains(&ck) {
                live_map.entry(c.uuid.clone()).or_insert(c);
            }
        }

        let mut list: Vec<ShipComponent> = live_map.into_values().collect();
        list.sort_by(|a, b| {
            a.category
                .cmp(&b.category)
                .then(a.size.cmp(&b.size))
                .then(b.stats.burst_dps.partial_cmp(&a.stats.burst_dps).unwrap_or(std::cmp::Ordering::Equal))
                .then(a.name.cmp(&b.name))
        });

        let cache_rows: Vec<(String, String, i64, String, String, String)> = list
            .iter()
            .filter_map(|c| {
                serde_json::to_string(c)
                    .ok()
                    .map(|j| (c.uuid.clone(), c.category.clone(), c.size, c.sub_type.clone(), c.name.clone(), j))
            })
            .collect();
        store.upsert_cached_components(&cache_rows);

        *self.components.lock().unwrap_or_else(|e| e.into_inner()) = list;
        if live_fetched > 0 {
            let now = now_epoch();
            *self.last_live_sync.lock().unwrap_or_else(|e| e.into_inner()) = now;
            self.live_synced.store(true, Ordering::Relaxed);
        }

        json!({
            "ok": true,
            "live_fetched": live_fetched,
            "total_catalog": self.component_count(),
            "live_synced": self.is_live_synced(),
        })
    }

    pub async fn resolve_ship(
        &self,
        http: &reqwest::Client,
        store: &MemoryStore,
        raw_ship_query: &str,
        current_planet: &str,
    ) -> ShipSpec {
        match self.resolve_ship_strict(http, store, raw_ship_query, current_planet).await {
            Ok(sp) => sp,
            Err(_) => {
                let mut base_spec = {
                    let ships = self.ships.lock().unwrap_or_else(|e| e.into_inner());
                    ships
                        .get("rsi-zeus-es")
                        .cloned()
                        .unwrap_or_else(|| seed_curated_ships(&seed_curated_components()).remove("rsi-zeus-es").unwrap())
                };
                self.enrich_spec_with_loadout_and_upgrades(&mut base_spec, store, current_planet);
                base_spec
            }
        }
    }

    pub async fn resolve_ship_strict(
        &self,
        http: &reqwest::Client,
        store: &MemoryStore,
        raw_ship_query: &str,
        current_planet: &str,
    ) -> Result<ShipSpec, String> {
        let query = extract_hull_query(raw_ship_query);
        let q_low = query.to_lowercase();
        if q_low.is_empty() {
            return Err("No ship name specified.".to_string());
        }

        // 1. Check in-memory ship map
        let cached_spec: Option<ShipSpec> = {
            let ships = self.ships.lock().unwrap_or_else(|e| e.into_inner());
            find_best_ship_in_map(&ships, &q_low)
        };

        let mut base_spec = if let Some(sp) = cached_spec {
            if sp.source == "curated_offline" || (sp.source == "scunpacked_live" && sp.parse_schema_ver < SHIP_PARSE_SCHEMA_VER) {
                let idx_slug = {
                    let idx = self.vehicle_index.lock().unwrap_or_else(|e| e.into_inner());
                    find_slug_in_vehicle_index(&idx, &q_low)
                };
                let live_q = idx_slug.as_deref().unwrap_or(&sp.slug);
                match self.fetch_live_vehicle(http, store, live_q).await {
                    Some(live_sp) => live_sp,
                    None => sp,
                }
            } else {
                sp
            }
        } else {
            // 2. Check SQLite ship cache (re-parse live if schema version upgraded)
            let from_sql = store
                .load_cached_ship(&query)
                .and_then(|(raw, _)| serde_json::from_str::<ShipSpec>(&raw).ok());
            if let Some(sp) = from_sql {
                if sp.source == "scunpacked_live" && sp.parse_schema_ver < SHIP_PARSE_SCHEMA_VER {
                    if let Some(live_sp) = self.fetch_live_vehicle(http, store, &sp.slug).await {
                        live_sp
                    } else {
                        self.ships
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .insert(sp.slug.clone(), sp.clone());
                        sp
                    }
                } else {
                    self.ships
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .insert(sp.slug.clone(), sp.clone());
                    sp
                }
            } else {
                // 3. Check 300-ship vehicle_index to find exact slug before live SC Wiki fetch
                let idx_slug = {
                    let idx = self.vehicle_index.lock().unwrap_or_else(|e| e.into_inner());
                    find_slug_in_vehicle_index(&idx, &q_low)
                };
                let live_q = idx_slug.as_deref().unwrap_or(&query);
                if let Some(live_sp) = self.fetch_live_vehicle(http, store, live_q).await {
                    live_sp
                } else {
                    return Err(format!("Could not find ship '{query}' in the Star Citizen catalog."));
                }
            }
        };

        self.enrich_spec_with_loadout_and_upgrades(&mut base_spec, store, current_planet);
        Ok(base_spec)
    }

    pub fn resolve_ship_if_known_offline(
        &self,
        store: &MemoryStore,
        raw_ship_query: &str,
        current_planet: &str,
    ) -> Option<ShipSpec> {
        let query = extract_hull_query(raw_ship_query);
        let q_low = query.to_lowercase();
        if q_low.is_empty() {
            return None;
        }
        let mut base_spec = {
            let ships = self.ships.lock().unwrap_or_else(|e| e.into_inner());
            find_best_ship_in_map(&ships, &q_low)
        }
        .or_else(|| {
            store
                .load_cached_ship(&query)
                .and_then(|(raw, _)| serde_json::from_str::<ShipSpec>(&raw).ok())
        })?;
        self.enrich_spec_with_loadout_and_upgrades(&mut base_spec, store, current_planet);
        Some(base_spec)
    }

    pub fn resolve_ship_offline(
        &self,
        store: &MemoryStore,
        raw_ship_query: &str,
        current_planet: &str,
    ) -> ShipSpec {
        let query = extract_hull_query(raw_ship_query);
        let q_low = query.to_lowercase();
        let mut base_spec = {
            let ships = self.ships.lock().unwrap_or_else(|e| e.into_inner());
            find_best_ship_in_map(&ships, &q_low)
                .or_else(|| ships.get("rsi-zeus-es").cloned())
                .unwrap_or_else(|| seed_curated_ships(&seed_curated_components()).remove("rsi-zeus-es").unwrap())
        };
        self.enrich_spec_with_loadout_and_upgrades(&mut base_spec, store, current_planet);
        base_spec
    }

    async fn fetch_live_vehicle(
        &self,
        http: &reqwest::Client,
        store: &MemoryStore,
        query: &str,
    ) -> Option<ShipSpec> {
        let clean_q = query.trim();
        if clean_q.is_empty() {
            return None;
        }
        // Reject showroom/display slugs
        let is_display = |s: &Value| {
            let slug = s["slug"].as_str().unwrap_or("").to_lowercase();
            let cls = s["class_name"].as_str().unwrap_or("").to_lowercase();
            slug.ends_with("-display") || cls.ends_with("_display") || slug.contains("display")
        };

        // Try direct vehicle lookup by slug / name / class_name
        let encoded: String = url::form_urlencoded::byte_serialize(clean_q.as_bytes()).collect();
        let direct_url = format!("{SCW_BASE}/vehicles/{encoded}");
        if let Ok(resp) = http
            .get(&direct_url)
            .header("User-Agent", "AETHER-SC-Companion/0.5")
            .timeout(std::time::Duration::from_secs(6))
            .send()
            .await
        {
            if resp.status().is_success() {
                if let Ok(v) = resp.json::<Value>().await {
                    if v["data"].is_object() && !is_display(&v["data"]) {
                        if let Some(spec) = self.build_spec_from_scw_vehicle(&v["data"]) {
                            if let Ok(raw) = serde_json::to_string(&spec) {
                                store.upsert_cached_ship(&spec.slug, &spec.name, &spec.class_name, &raw);
                            }
                            let mut ships_map = self.ships.lock().unwrap_or_else(|e| e.into_inner());
                            ships_map.retain(|k, v| !(v.source == "curated_offline" && v.name.eq_ignore_ascii_case(&spec.name) && k != &spec.slug));
                            ships_map.insert(spec.slug.clone(), spec.clone());
                            return Some(spec);
                        }
                    }
                }
            }
        }

        // Fallback search by longest distinctive token (handles "Constellation Andromeda" -> "Constellation Mk IV Andromeda")
        let q_low_for_match = clean_q.to_lowercase();
        let tokens: Vec<String> = clean_q
            .split(|c: char| !c.is_alphanumeric())
            .map(|t| t.trim().to_lowercase())
            .filter(|t| t.len() >= 3 && t != "mk" && t != "ii" && t != "iv")
            .collect();
        let search_tok = tokens
            .iter()
            .max_by_key(|t| t.len())
            .cloned()
            .unwrap_or_else(|| clean_q.to_string());
        let search_url = format!(
            "{SCW_BASE}/vehicles?filter[name]={}&page[size]=15",
            url::form_urlencoded::byte_serialize(search_tok.as_bytes()).collect::<String>()
        );
        let resp = http
            .get(&search_url)
            .header("User-Agent", "AETHER-SC-Companion/0.5")
            .timeout(std::time::Duration::from_secs(6))
            .send()
            .await
            .ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let list_val: Value = resp.json().await.ok()?;
        let items = list_val["data"].as_array()?;
        let best_slug = items
            .iter()
            .filter(|it| !is_display(it))
            .filter_map(|it| {
                let n = it["name"].as_str().unwrap_or("").to_lowercase();
                let sl = it["slug"].as_str().unwrap_or("").to_lowercase();
                let tok_hits = tokens.iter().filter(|t| n.contains(t.as_str()) || sl.contains(t.as_str())).count();
                if tok_hits == 0 || (tokens.len() > 1 && tok_hits * 2 < tokens.len()) {
                    return None;
                }
                let mut score: i32 = tok_hits as i32 * 25;
                if n == q_low_for_match || sl == q_low_for_match {
                    score += 100;
                }
                if !sl.contains("collector") && !sl.contains("wikelo") && !sl.contains("exec") {
                    score += 5;
                }
                if it["is_spaceship"].as_bool() == Some(true) {
                    score += 10;
                }
                it["slug"].as_str().map(|s| (score, s.to_string()))
            })
            .max_by_key(|(sc, _)| *sc)?
            .1;

        // Fetch full vehicle payload with ports
        let full_resp = http
            .get(format!("{SCW_BASE}/vehicles/{best_slug}"))
            .header("User-Agent", "AETHER-SC-Companion/0.5")
            .timeout(std::time::Duration::from_secs(6))
            .send()
            .await
            .ok()?;
        if !full_resp.status().is_success() {
            return None;
        }
        let full_val: Value = full_resp.json().await.ok()?;
        let spec = self.build_spec_from_scw_vehicle(&full_val["data"])?;
        if let Ok(raw) = serde_json::to_string(&spec) {
            store.upsert_cached_ship(&spec.slug, &spec.name, &spec.class_name, &raw);
        }
        {
            let mut ships_map = self.ships.lock().unwrap_or_else(|e| e.into_inner());
            ships_map.retain(|k, v| !(v.source == "curated_offline" && v.name.eq_ignore_ascii_case(&spec.name) && k != &spec.slug));
            ships_map.insert(spec.slug.clone(), spec.clone());
        }
        Some(spec)
    }

    pub(crate) fn build_spec_from_scw_vehicle(&self, d: &Value) -> Option<ShipSpec> {
        let slug = d["slug"].as_str()?.trim().to_string();
        let name = d["name"].as_str()?.trim().to_string();
        let class_name = d["class_name"].as_str().unwrap_or(&slug).to_string();
        let mfg = d["manufacturer"]["name"].as_str().unwrap_or("RSI").to_string();
        let role = d["career"]
            .as_str()
            .or_else(|| d["role"].as_str())
            .unwrap_or("Multi-Role")
            .to_string();
        let len = d["dimension"]["length"].as_f64().unwrap_or(30.0) as f32;
        let wid = d["dimension"]["width"].as_f64().unwrap_or(20.0) as f32;
        let hgt = d["dimension"]["height"].as_f64().unwrap_or(8.0) as f32;
        let hull_hp = d["health"].as_f64().unwrap_or(25000.0);
        let scm_mps = d["speed"]["scm"].as_f64().unwrap_or(200.0);
        let nav_max_mps = d["speed"]["max"].as_f64().unwrap_or(1050.0);
        let cargo_scu = d["cargo_capacity"].as_f64().unwrap_or(0.0);
        let crew_max = d["crew"]["max"].as_i64().unwrap_or(1);
        let pitch_deg_s = d["agility"]["pitch"].as_f64().unwrap_or(32.0);
        let yaw_deg_s = d["agility"]["yaw"].as_f64().unwrap_or(32.0);
        let roll_deg_s = d["agility"]["roll"].as_f64().unwrap_or(105.0);
        let h2_fuel_capacity = d["fuel"]["capacity"].as_f64().unwrap_or(8.0);
        let qt_fuel_capacity = d["quantum"]["quantum_fuel_capacity"].as_f64().unwrap_or(4.0);
        let qt_base_range_m = d["quantum"]["quantum_range"].as_f64().unwrap_or(0.0);
        let base_ir = d["emission"]["ir"].as_f64().unwrap_or(4500.0);
        let base_em = d["emission"]["em_idle"].as_f64().unwrap_or(8000.0);
        let chassis = infer_chassis_archetype(&name, len, wid, cargo_scu);

        let catalog = self.components.lock().unwrap_or_else(|e| e.into_inner());
        let mut leaves: Vec<RawPortLeaf> = Vec::new();
        if let Some(ports) = d["ports"].as_array() {
            collect_port_leaves(ports, "", 0, &mut leaves);
        }

        let mut grouped: HashMap<String, (String, String, i64, i64, bool, Option<ShipComponent>)> = HashMap::new();
        let mut counts: HashMap<String, usize> = HashMap::new();
        for leaf in leaves {
            *counts.entry(leaf.group_id.clone()).or_insert(0) += 1;
            let entry = grouped.entry(leaf.group_id.clone()).or_insert_with(|| {
                let stock = leaf
                    .equipped_uuid
                    .as_deref()
                    .and_then(|u| catalog.iter().find(|c| c.uuid == u).cloned())
                    .or_else(|| {
                        leaf.equipped_name
                            .as_deref()
                            .filter(|n| !n.is_empty() && !n.contains("PLACEHOLDER"))
                            .and_then(|n| find_component_by_name(&catalog, n, Some(&leaf.category)))
                    })
                    .or_else(|| leaf.inline_item);
                (leaf.label, leaf.category, leaf.min_size, leaf.max_size, leaf.exact_size_only, stock)
            });
            entry.2 = entry.2.min(leaf.min_size);
            entry.3 = entry.3.max(leaf.max_size);
        }
        drop(catalog);

        let slot_groups = finalize_slot_groups(grouped, counts);
        if slot_groups.is_empty() {
            return None;
        }
        let base_totals = compute_totals(&slot_groups, 0, qt_fuel_capacity, qt_base_range_m, base_em, base_ir);
        let installed_totals = base_totals.clone();
        let current_totals = base_totals.clone();
        let all_ships_catalog = self.vehicle_index.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let available_ships = self.available_ship_names();

        Some(ShipSpec {
            slug,
            name,
            class_name,
            manufacturer: mfg,
            role,
            chassis_archetype: chassis,
            dimensions: [len, wid, hgt],
            hull_hp,
            scm_mps,
            nav_max_mps,
            cargo_scu,
            crew_max,
            pitch_deg_s,
            yaw_deg_s,
            roll_deg_s,
            h2_fuel_capacity,
            qt_fuel_capacity,
            qt_base_range_m,
            base_ir,
            base_em,
            source: "scunpacked_live".to_string(),
            slot_groups,
            base_totals,
            installed_totals,
            current_totals,
            modified_slots: 0,
            installed_slots: 0,
            planned_slots: 0,
            saved_hangar_ships: Vec::new(),
            owned_hangar_ships: Vec::new(),
            hangar_status: None,
            hardpoint_envelope: String::new(),
            parse_schema_ver: SHIP_PARSE_SCHEMA_VER,
            all_ships_catalog,
            available_ships,
        })
    }

    pub fn all_ships_catalog_summary(&self) -> Vec<Value> {
        let mut out = self.vehicle_index.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let mut seen: HashSet<String> = out
            .iter()
            .filter_map(|v| v["name"].as_str().map(|n| n.to_lowercase()))
            .collect();
        for s in self.ships.lock().unwrap_or_else(|e| e.into_inner()).values() {
            if seen.insert(s.name.to_lowercase()) {
                out.push(json!({
                    "slug": s.slug,
                    "name": s.name,
                    "class_name": s.class_name,
                    "manufacturer": s.manufacturer,
                    "role": s.role,
                    "size_class": 3,
                }));
            }
        }
        out.sort_by(|a, b| {
            a["name"]
                .as_str()
                .unwrap_or("")
                .cmp(b["name"].as_str().unwrap_or(""))
        });
        out
    }

    pub fn is_component_compatible_with_ship(&self, spec: &ShipSpec, comp: &ShipComponent) -> bool {
        spec.slot_groups.iter().any(|s| is_compatible_for_slot(comp, s))
    }

    pub fn fuzzy_extract_ship_from_utterance(&self, store: &MemoryStore, utterance: &str) -> Option<String> {
        let low = utterance.trim().to_lowercase();
        if low.is_empty() {
            return None;
        }
        let clean: String = low
            .chars()
            .map(|c| if c.is_alphanumeric() || c.is_whitespace() || c == '-' { c } else { ' ' })
            .collect();
        let padded = format!(" {clean} ");

        let mut candidates: Vec<String> = Vec::new();
        for h in store.list_hangar_ships() {
            if let Some(n) = h["ship_name"].as_str() {
                candidates.push(n.to_string());
            }
        }
        for n in self.available_ship_names() {
            candidates.push(n);
        }
        candidates.sort_by(|a, b| b.len().cmp(&a.len()).then(a.cmp(b)));
        let mut seen_cand: HashSet<String> = HashSet::new();
        candidates.retain(|c| seen_cand.insert(c.to_lowercase()));

        // Pass 1: exact padded phrase match (longest candidate wins)
        for c in &candidates {
            let cl = c.to_lowercase();
            if cl.len() >= 3 && padded.contains(&format!(" {cl} ")) {
                return Some(c.clone());
            }
        }

        // Pass 2: typo-tolerant sliding n-gram token match (guarded against single-word English collisions)
        let u_toks: Vec<&str> = clean
            .split(|c: char| !c.is_alphanumeric())
            .filter(|t| !t.is_empty())
            .collect();
        if u_toks.is_empty() {
            return None;
        }
        let non_ship_words: HashSet<&str> = [
            "upgrade", "upgrades", "shield", "shields", "quantum", "drive", "drives", "weapon", "weapons",
            "cannon", "cannons", "repeater", "repeaters", "power", "plant", "cooler", "coolers", "missile",
            "missiles", "generator", "generators", "component", "components", "loadout", "ship", "ships",
            "about", "would", "could", "should", "where", "there", "which", "current", "flying", "bringing",
            "falcon", "millennium",
        ]
        .into_iter()
        .collect();

        let mut best: Option<(usize, usize, String)> = None; // (dist_sum, len_diff, ship_name)
        for c in &candidates {
            let c_low = c.to_lowercase();
            let c_toks: Vec<&str> = c_low
                .split(|ch: char| !ch.is_alphanumeric())
                .filter(|t| !t.is_empty())
                .collect();
            if c_toks.is_empty() || c_toks.len() > 4 || u_toks.len() < c_toks.len() {
                continue;
            }
            // For single-token ships, require at least 6 chars so fuzzy won't hit short words like "mule"/"raft"/"ion"
            if c_toks.len() == 1 && c_toks[0].chars().count() < 6 {
                continue;
            }
            for win in u_toks.windows(c_toks.len()) {
                if c_toks.len() == 1 && (non_ship_words.contains(win[0]) || win[0].chars().count() < 5) {
                    continue;
                }
                if win.iter().all(|w| w.chars().count() < 4) {
                    continue;
                }
                let mut dist_sum = 0usize;
                let mut all_ok = true;
                let mut has_long = false;
                for (ut, ct) in win.iter().zip(c_toks.iter()) {
                    if ct.chars().count() >= 4 {
                        has_long = true;
                    }
                    if let Some(d) = fuzzy_token_distance(ut, ct) {
                        dist_sum += d;
                    } else {
                        all_ok = false;
                        break;
                    }
                }
                if all_ok && has_long {
                    let cand_tuple = (dist_sum, c.len(), c.clone());
                    let replace = match &best {
                        None => true,
                        Some((bd, bl, _)) => dist_sum < *bd || (dist_sum == *bd && c.len() < *bl),
                    };
                    if replace {
                        best = Some(cand_tuple);
                    }
                }
            }
        }
        best.map(|(_, _, nm)| nm)
    }

    pub fn available_ship_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .ships
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .values()
            .map(|s| s.name.clone())
            .collect();
        for v in self.vehicle_index.lock().unwrap_or_else(|e| e.into_inner()).iter() {
            if let Some(n) = v["name"].as_str() {
                names.push(n.to_string());
            }
        }
        names.sort();
        names.dedup();
        names
    }

    fn enrich_spec_with_loadout_and_upgrades(
        &self,
        spec: &mut ShipSpec,
        store: &MemoryStore,
        current_planet: &str,
    ) {
        let installed = store.get_installed_profile(&spec.slug);
        let planned = store.get_custom_loadout(&spec.slug);
        let catalog = self.components.lock().unwrap_or_else(|e| e.into_inner());
        let planet_clean = normalize_planet_name(current_planet);

        let mut installed_count = 0usize;
        let mut planned_count = 0usize;
        for slot in &mut spec.slot_groups {
            slot.exact_size_only = is_exact_size_category(&slot.category);
            if slot.exact_size_only {
                slot.min_size = slot.max_size;
            } else if slot.min_size <= 0 || slot.min_size > slot.max_size {
                slot.min_size = 1;
            }
            // Re-hydrate stock item from live catalog if live catalog has fresher shops/stats
            if let Some(ref st) = slot.stock_item {
                if let Some(fresher) = catalog
                    .iter()
                    .find(|c| c.uuid == st.uuid || c.name.eq_ignore_ascii_case(&st.name))
                {
                    slot.stock_item = Some(fresher.clone());
                }
            }

            let inst_item = installed
                .get(&slot.group_id)
                .and_then(|raw| serde_json::from_str::<ShipComponent>(raw).ok());
            slot.has_custom_installed = inst_item.is_some();
            if slot.has_custom_installed {
                installed_count += 1;
            }
            slot.installed_item = inst_item.or_else(|| slot.stock_item.clone());

            let plan_item = planned
                .get(&slot.group_id)
                .and_then(|raw| serde_json::from_str::<ShipComponent>(raw).ok());
            slot.has_planned_swap = plan_item.is_some();
            if slot.has_planned_swap {
                planned_count += 1;
            }

            slot.equipped_item = plan_item.or_else(|| slot.installed_item.clone());
            slot.modified = slot.has_planned_swap;

            let baseline_score = slot
                .installed_item
                .as_ref()
                .map(component_upgrade_score)
                .unwrap_or(0.0);
            let active_score = slot
                .equipped_item
                .as_ref()
                .map(component_upgrade_score)
                .unwrap_or(baseline_score);
            let compare_score = active_score.max(baseline_score);
            let eq_name = slot
                .equipped_item
                .as_ref()
                .map(|c| c.name.as_str())
                .unwrap_or("");

            // Prefer purchasable in-game shop upgrades over unbuyable loot-only (0 aUEC) items, and never self-recommend.
            let buyable_best = catalog
                .iter()
                .filter(|c| {
                    is_compatible_for_slot(c, slot)
                        && !c.shops.is_empty()
                        && c.lowest_price_auec > 0
                        && !c.name.eq_ignore_ascii_case(eq_name)
                })
                .max_by(|a, b| {
                    component_upgrade_score(a)
                        .partial_cmp(&component_upgrade_score(b))
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
                .filter(|c| component_upgrade_score(c) > compare_score + 0.5)
                .cloned();
            let best = buyable_best.or_else(|| {
                catalog
                    .iter()
                    .filter(|c| is_compatible_for_slot(c, slot) && !c.name.eq_ignore_ascii_case(eq_name))
                    .max_by(|a, b| {
                        component_upgrade_score(a)
                            .partial_cmp(&component_upgrade_score(b))
                            .unwrap_or(std::cmp::Ordering::Equal)
                    })
                    .filter(|c| component_upgrade_score(c) > compare_score + 0.5)
                    .cloned()
            });

            let local = if planet_clean.is_empty() {
                None
            } else {
                catalog
                    .iter()
                    .filter(|c| {
                        is_compatible_for_slot(c, slot)
                            && component_sold_at_planet(c, &planet_clean)
                            && !c.name.eq_ignore_ascii_case(eq_name)
                    })
                    .max_by(|a, b| {
                        component_upgrade_score(a)
                            .partial_cmp(&component_upgrade_score(b))
                            .unwrap_or(std::cmp::Ordering::Equal)
                    })
                    .filter(|c| component_upgrade_score(c) > compare_score + 0.5)
                    .cloned()
            };

            slot.upgrade_note = build_upgrade_note(slot, best.as_ref(), local.as_ref(), &planet_clean);
            slot.best_upgrade = best;
            slot.local_upgrade = local;
        }
        drop(catalog);

        spec.base_totals = compute_totals(&spec.slot_groups, 0, spec.qt_fuel_capacity, spec.qt_base_range_m, spec.base_em, spec.base_ir);
        spec.installed_totals = compute_totals(&spec.slot_groups, 1, spec.qt_fuel_capacity, spec.qt_base_range_m, spec.base_em, spec.base_ir);
        spec.current_totals = compute_totals(&spec.slot_groups, 2, spec.qt_fuel_capacity, spec.qt_base_range_m, spec.base_em, spec.base_ir);
        spec.installed_slots = installed_count;
        spec.planned_slots = planned_count;
        spec.modified_slots = planned_count;
        spec.hardpoint_envelope = format_hardpoint_envelope(spec);
        self.sync_ship_schema_to_store(store, spec);
        spec.hangar_status = store.get_hangar_ship(&spec.slug);
        spec.owned_hangar_ships = store.list_hangar_ships();
        spec.saved_hangar_ships = store.list_saved_ship_profiles();
        spec.all_ships_catalog = self.vehicle_index.lock().unwrap_or_else(|e| e.into_inner()).clone();
        spec.available_ships = self.available_ship_names();
    }

    pub fn sync_ship_schema_to_store(&self, store: &MemoryStore, spec: &ShipSpec) {
        let rows: Vec<(String, String, String, usize, i64, i64, bool, String)> = spec
            .slot_groups
            .iter()
            .map(|s| {
                (
                    s.group_id.clone(),
                    s.label.clone(),
                    s.category.clone(),
                    s.count,
                    s.min_size,
                    s.max_size,
                    s.exact_size_only,
                    s.stock_item.as_ref().map(|c| c.name.clone()).unwrap_or_default(),
                )
            })
            .collect();
        store.upsert_ship_hardpoint_schema(&spec.slug, &rows);
    }

    pub fn check_component_compatibility(
        &self,
        spec: &ShipSpec,
        category_or_slot: &str,
        requested_size: Option<i64>,
        item_query: Option<&str>,
    ) -> Value {
        let iq = item_query.map(clean_component_query).unwrap_or_default();
        let cat_arg = category_or_slot.trim();
        let mut comp_opt: Option<ShipComponent> = None;
        if !iq.is_empty() {
            let comps = self.components.lock().unwrap_or_else(|e| e.into_inner());
            comp_opt = comps
                .iter()
                .filter(|c| c.name.to_lowercase() == iq || c.slug.to_lowercase() == iq || c.name.to_lowercase().contains(&iq))
                .max_by_key(|c| if c.name.eq_ignore_ascii_case(&iq) { 100 } else { 10 })
                .cloned();
        }

        if let Some(comp) = comp_opt {
            let matching_slots: Vec<&ShipHardpointSlot> = spec
                .slot_groups
                .iter()
                .filter(|s| category_matches(&comp.category, &s.category.to_lowercase()))
                .collect();
            if matching_slots.is_empty() {
                return json!({
                    "ok": true,
                    "compatible": false,
                    "ship_name": spec.name,
                    "requested_item": comp.name,
                    "requested_size": comp.size,
                    "category": comp.category,
                    "reason": format!("No — a {} does not have any {} hardpoints, so {} (Size {}) cannot fit.", spec.name, comp.category, comp.name, comp.size),
                });
            }
            if let Some(fit) = matching_slots.iter().find(|s| is_compatible_for_slot(&comp, s)) {
                let bound = if fit.exact_size_only {
                    format!("exact Size {}", fit.max_size)
                } else {
                    format!("Size {}..={}", fit.min_size, fit.max_size)
                };
                return json!({
                    "ok": true,
                    "compatible": true,
                    "ship_name": spec.name,
                    "requested_item": comp.name,
                    "requested_size": comp.size,
                    "slot_group": fit.group_id,
                    "slot_label": fit.label,
                    "allowed_min_size": fit.min_size,
                    "allowed_max_size": fit.max_size,
                    "exact_size_only": fit.exact_size_only,
                    "reason": format!("Yes — {} (Size {}) fits {} on your {} ({}×, accepts {}).", comp.name, comp.size, fit.label, spec.name, fit.count, bound),
                });
            }
            let limits: Vec<String> = matching_slots
                .iter()
                .map(|s| {
                    if s.exact_size_only {
                        format!("{} ({}× EXACT Size {} ONLY)", s.label, s.count, s.max_size)
                    } else {
                        format!("{} ({}× Size {}–{} max)", s.label, s.count, s.min_size, s.max_size)
                    }
                })
                .collect();
            let first = matching_slots[0];
            let alt_comps = self.compatible_alternatives_for_slot(first, 3);
            let alt_summary = format_alternatives_sentence(&spec.name, first, &alt_comps);
            return json!({
                "ok": true,
                "compatible": false,
                "ship_name": spec.name,
                "requested_item": comp.name,
                "requested_size": comp.size,
                "allowed_min_size": first.min_size,
                "allowed_max_size": first.max_size,
                "exact_size_only": first.exact_size_only,
                "recommended_alternatives": alt_comps,
                "reason": format!("No — {} cannot equip {} (Size {}). Your {} accepts: {}.{}", spec.name, comp.name, comp.size, spec.name, limits.join("; "), alt_summary),
            });
        }

        // Fallback: check pure (category_or_slot + requested_size), e.g. Size 5 QuantumDrive on Gladius
        let cat_low = cat_arg.to_lowercase();
        if cat_low.is_empty() || matches!(cat_low.as_str(), "all" | "any" | "hardpoint" | "hardpoints") {
            return json!({
                "ok": true,
                "compatible": false,
                "ship_name": spec.name,
                "category": cat_arg,
                "requested_size": requested_size,
                "reason": format!("Specify which component type you want to check for {} ({}).", spec.name, format_hardpoint_envelope(spec)),
            });
        }
        let matching_slots: Vec<&ShipHardpointSlot> = if let Some(exact_sl) = self.resolve_slot_group(spec, Some(cat_arg), None) {
            vec![exact_sl]
        } else {
            spec.slot_groups
                .iter()
                .filter(|s| category_matches(&s.category, &cat_low))
                .collect()
        };
        if matching_slots.is_empty() {
            return json!({
                "ok": true,
                "compatible": false,
                "ship_name": spec.name,
                "category": cat_arg,
                "requested_size": requested_size,
                "reason": format!("No — a {} has no '{}' hardpoints ({}).", spec.name, cat_arg, format_hardpoint_envelope(spec)),
            });
        }
        let Some(req_sz) = requested_size.filter(|&sz| sz > 0) else {
            let first = matching_slots[0];
            let alt_comps = self.compatible_alternatives_for_slot(first, 3);
            let alt_summary = format_alternatives_sentence(&spec.name, first, &alt_comps);
            let limits: Vec<String> = matching_slots
                .iter()
                .map(|s| {
                    if s.exact_size_only {
                        format!("{}: {}× EXACT Size {}", s.label, s.count, s.max_size)
                    } else {
                        format!("{}: {}× Size {}–{}", s.label, s.count, s.min_size, s.max_size)
                    }
                })
                .collect();
            return json!({
                "ok": true,
                "compatible": true,
                "ship_name": spec.name,
                "category": first.category,
                "allowed_min_size": first.min_size,
                "allowed_max_size": first.max_size,
                "exact_size_only": first.exact_size_only,
                "recommended_alternatives": alt_comps,
                "reason": format!("{} hardpoint limits: {}.{}", spec.name, limits.join("; "), alt_summary),
            });
        };

        if let Some(fit) = matching_slots.iter().find(|s| {
            if s.exact_size_only {
                req_sz == s.max_size
            } else {
                req_sz >= s.min_size && req_sz <= s.max_size
            }
        }) {
            return json!({
                "ok": true,
                "compatible": true,
                "ship_name": spec.name,
                "slot_label": fit.label,
                "requested_size": req_sz,
                "allowed_min_size": fit.min_size,
                "allowed_max_size": fit.max_size,
                "exact_size_only": fit.exact_size_only,
                "reason": format!("Yes — Size {} fits {} on a {} ({}×, {}).", req_sz, fit.label, spec.name, fit.count, if fit.exact_size_only { format!("EXACT Size {}", fit.max_size) } else { format!("Size {}–{}", fit.min_size, fit.max_size) }),
            });
        }

        let first = matching_slots[0];
        let limits: Vec<String> = matching_slots
            .iter()
            .map(|s| {
                if s.exact_size_only {
                    format!("{} ({}× EXACT Size {} ONLY)", s.label, s.count, s.max_size)
                } else {
                    format!("{} ({}× up to Size {})", s.label, s.count, s.max_size)
                }
            })
            .collect();
        let alt_comps = self.compatible_alternatives_for_slot(first, 3);
        let alt_summary = format_alternatives_sentence(&spec.name, first, &alt_comps);
        json!({
            "ok": true,
            "compatible": false,
            "ship_name": spec.name,
            "category": first.category,
            "requested_size": req_sz,
            "allowed_min_size": first.min_size,
            "allowed_max_size": first.max_size,
            "exact_size_only": first.exact_size_only,
            "recommended_alternatives": alt_comps,
            "reason": format!("No — a Size {} {} CANNOT fit in a {}. Allowed on {}: {}.{}", req_sz, first.category, spec.name, spec.name, limits.join("; "), alt_summary),
        })
    }

    fn compatible_alternatives_for_slot(&self, slot: &ShipHardpointSlot, limit: usize) -> Vec<ShipComponent> {
        let mut list = self.filter_components(
            Some(&slot.category),
            None,
            if slot.exact_size_only { Some(slot.max_size) } else { None },
            if slot.exact_size_only { None } else { Some(slot.max_size) },
            None,
            None,
            limit.max(6),
        );
        // Prioritize buyable shop items first when recommending valid upgrades
        list.sort_by(|a, b| {
            let ba = !a.shops.is_empty() && a.lowest_price_auec > 0;
            let bb = !b.shops.is_empty() && b.lowest_price_auec > 0;
            bb.cmp(&ba)
                .then(
                    component_upgrade_score(b)
                        .partial_cmp(&component_upgrade_score(a))
                        .unwrap_or(std::cmp::Ordering::Equal),
                )
        });
        list.truncate(limit);
        list
    }

    pub fn filter_components(
        &self,
        category: Option<&str>,
        sub_type: Option<&str>,
        size: Option<i64>,
        max_size: Option<i64>,
        planet: Option<&str>,
        query: Option<&str>,
        limit: usize,
    ) -> Vec<ShipComponent> {
        self.filter_components_for_ship(None, category, sub_type, size, max_size, planet, query, limit)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn filter_components_for_ship(
        &self,
        ship_cap: Option<&ShipSpec>,
        category: Option<&str>,
        sub_type: Option<&str>,
        size: Option<i64>,
        max_size: Option<i64>,
        planet: Option<&str>,
        query: Option<&str>,
        limit: usize,
    ) -> Vec<ShipComponent> {
        let cat_low = category.unwrap_or("").trim().to_lowercase();
        let sub_low = sub_type.unwrap_or("").trim().to_lowercase();
        let pl_norm = planet.map(normalize_planet_name).unwrap_or_default();
        let q_low = query.map(clean_component_query).unwrap_or_default();

        let comps = self.components.lock().unwrap_or_else(|e| e.into_inner());
        let cap_max = max_size.or_else(|| if size.is_none() && ship_cap.is_none() { Some(5) } else { None });
        let mut results: Vec<ShipComponent> = comps
            .iter()
            .filter(|c| {
                if let Some(sp) = ship_cap {
                    if !self.is_component_compatible_with_ship(sp, c) {
                        return false;
                    }
                }
                if !cat_low.is_empty() && !category_matches(&c.category, &cat_low) {
                    return false;
                }
                if !sub_low.is_empty() && !c.sub_type.to_lowercase().contains(&sub_low) {
                    return false;
                }
                if let Some(exact_sz) = size.filter(|&s| s > 0) {
                    if c.size != exact_sz {
                        return false;
                    }
                }
                if let Some(msz) = cap_max.filter(|&s| s > 0) {
                    if c.size > msz {
                        return false;
                    }
                }
                if !pl_norm.is_empty() && !component_sold_at_planet(c, &pl_norm) {
                    return false;
                }
                if !q_low.is_empty()
                    && !c.name.to_lowercase().contains(&q_low)
                    && !c.sub_type.to_lowercase().contains(&q_low)
                    && !c.manufacturer.to_lowercase().contains(&q_low)
                {
                    return false;
                }
                true
            })
            .cloned()
            .collect();

        results.sort_by(|a, b| {
            let ba = !a.shops.is_empty() && a.lowest_price_auec > 0;
            let bb = !b.shops.is_empty() && b.lowest_price_auec > 0;
            bb.cmp(&ba)
                .then(b.size.cmp(&a.size))
                .then(
                    component_upgrade_score(b)
                        .partial_cmp(&component_upgrade_score(a))
                        .unwrap_or(std::cmp::Ordering::Equal),
                )
                .then(a.name.cmp(&b.name))
        });
        results.truncate(limit.clamp(1, 150));
        results
    }

    pub fn resolve_slot_group<'a>(
        &self,
        spec: &'a ShipSpec,
        slot_hint: Option<&str>,
        category_hint: Option<&str>,
    ) -> Option<&'a ShipHardpointSlot> {
        if let Some(sh) = slot_hint.map(str::trim).filter(|s| !s.is_empty()) {
            let low = sh.to_lowercase();
            if let Some(exact) = spec
                .slot_groups
                .iter()
                .find(|g| g.group_id.eq_ignore_ascii_case(&low) || g.label.eq_ignore_ascii_case(&low))
            {
                return Some(exact);
            }
            if low.contains("turret") {
                if let Some(g) = spec.slot_groups.iter().find(|g| g.group_id.contains("turret")) {
                    return Some(g);
                }
            }
            if low.contains("nose") || low.contains("chin") || low.contains("main") || low.contains("pilot") {
                if let Some(g) = spec.slot_groups.iter().find(|g| g.group_id.contains("nose")) {
                    return Some(g);
                }
                if let Some(g) = spec.slot_groups.iter().find(|g| g.group_id.contains("pilot")) {
                    return Some(g);
                }
            }
            if low.contains("wing") {
                if let Some(g) = spec.slot_groups.iter().find(|g| g.group_id.contains("wing")) {
                    return Some(g);
                }
            }
            if low.contains("gun") || low.contains("weapon") || low.contains("cannon") || low.contains("repeater") {
                if let Some(g) = spec.slot_groups.iter().find(|g| g.category == "WeaponGun") {
                    return Some(g);
                }
            }
            if let Some(g) = spec
                .slot_groups
                .iter()
                .find(|g| g.label.to_lowercase().contains(&low) || g.category.to_lowercase().contains(&low))
            {
                return Some(g);
            }
        }
        if let Some(ch) = category_hint.map(str::trim).filter(|s| !s.is_empty()) {
            if let Some(g) = spec.slot_groups.iter().find(|g| category_matches(&g.category, &ch.to_lowercase())) {
                return Some(g);
            }
        }
        None
    }

    pub fn find_component_by_uuid(&self, uuid: &str) -> Option<ShipComponent> {
        let u = uuid.trim();
        if u.is_empty() {
            return None;
        }
        let comps = self.components.lock().unwrap_or_else(|e| e.into_inner());
        comps.iter().find(|c| c.uuid.eq_ignore_ascii_case(u)).cloned()
    }

    pub fn has_component_named(&self, item_query: &str) -> bool {
        let q = clean_component_query(item_query);
        if q.is_empty() {
            return false;
        }
        let comps = self.components.lock().unwrap_or_else(|e| e.into_inner());
        comps
            .iter()
            .any(|c| c.name.to_lowercase().contains(&q) || c.slug.to_lowercase().contains(&q))
    }

    pub fn best_matching_slot_for_item(
        &self,
        spec: &ShipSpec,
        item_query: &str,
        utterance_opt: Option<&str>,
    ) -> Option<ShipHardpointSlot> {
        let low_u = utterance_opt.unwrap_or("").to_lowercase();
        let cat_hint = {
            let q = clean_component_query(item_query);
            let comps = self.components.lock().unwrap_or_else(|e| e.into_inner());
            comps
                .iter()
                .find(|c| c.name.eq_ignore_ascii_case(&q) || c.slug.eq_ignore_ascii_case(&q))
                .or_else(|| comps.iter().find(|c| c.name.to_lowercase().contains(&q)))
                .map(|c| c.category.clone())
        };
        if let Some(cat) = cat_hint.as_deref() {
            if cat == "WeaponGun" {
                let slot_hint = if low_u.contains("turret") {
                    Some("turret_guns")
                } else if low_u.contains("wing") {
                    Some("wing_guns")
                } else if low_u.contains("nose") || low_u.contains("chin") || low_u.contains("main") || low_u.contains("pilot") {
                    Some("nose_guns")
                } else {
                    None
                };
                if let Some(sl) = self.resolve_slot_group(spec, slot_hint, Some(cat)) {
                    return Some(sl.clone());
                }
            }
            if let Some(sl) = self.resolve_slot_group(spec, None, Some(cat)) {
                return Some(sl.clone());
            }
        }
        None
    }

    pub fn find_component_matches(
        &self,
        item_query: &str,
        slot: &ShipHardpointSlot,
        sub_type: Option<&str>,
        planet: Option<&str>,
    ) -> Vec<ShipComponent> {
        let q = clean_component_query(item_query);
        let sub_low = sub_type.unwrap_or("").trim().to_lowercase();
        let pl_norm = planet.map(normalize_planet_name).unwrap_or_default();
        let comps = self.components.lock().unwrap_or_else(|e| e.into_inner());

        if let Some(uuid_hit) = comps
            .iter()
            .find(|c| c.uuid.eq_ignore_ascii_case(item_query.trim()) && is_compatible_for_slot(c, slot))
            .cloned()
        {
            return vec![uuid_hit];
        }

        let mut matches: Vec<ShipComponent> = comps
            .iter()
            .filter(|c| is_compatible_for_slot(c, slot))
            .filter(|c| sub_low.is_empty() || c.sub_type.to_lowercase().contains(&sub_low))
            .filter(|c| pl_norm.is_empty() || component_sold_at_planet(c, &pl_norm))
            .filter(|c| q.is_empty() || c.name.to_lowercase().contains(&q) || c.slug.to_lowercase().contains(&q))
            .cloned()
            .collect();

        // Exact name match wins immediately over substring ambiguity
        if !q.is_empty() {
            let exact: Vec<ShipComponent> = matches
                .iter()
                .filter(|c| c.name.to_lowercase() == q || c.slug.to_lowercase() == q)
                .cloned()
                .collect();
            if !exact.is_empty() {
                return exact;
            }
        }
        matches.sort_by(|a, b| {
            b.size
                .cmp(&a.size)
                .then(
                    component_upgrade_score(b)
                        .partial_cmp(&component_upgrade_score(a))
                        .unwrap_or(std::cmp::Ordering::Equal),
                )
        });
        matches
    }

    pub fn validate_slot_component(
        &self,
        spec: &ShipSpec,
        slot_id: &str,
        item_query: &str,
    ) -> Result<(ShipHardpointSlot, ShipComponent), String> {
        let Some(slot) = self.resolve_slot_group(spec, Some(slot_id), None) else {
            return Err(format!("Unknown hardpoint slot '{slot_id}' on {}.", spec.name));
        };
        let q = clean_component_query(item_query);
        if q.is_empty() {
            return Err("No component name specified.".to_string());
        }

        let comps = self.components.lock().unwrap_or_else(|e| e.into_inner());
        let any_match = comps
            .iter()
            .find(|c| c.uuid.eq_ignore_ascii_case(item_query.trim()))
            .cloned()
            .or_else(|| {
                comps
                    .iter()
                    .filter(|c| c.name.to_lowercase() == q || c.slug.to_lowercase() == q || c.name.to_lowercase().contains(&q))
                    .max_by_key(|c| {
                        let mut sc = if c.name.eq_ignore_ascii_case(&q) { 100 } else { 10 };
                        if category_matches(&c.category, &slot.category.to_lowercase()) {
                            sc += 50;
                        }
                        if c.size == slot.max_size {
                            sc += 25;
                        }
                        sc
                    })
                    .cloned()
            });

        let Some(comp) = any_match else {
            return Err(format!("Component '{item_query}' not found in the Star Citizen library."));
        };

        if !category_matches(&comp.category, &slot.category.to_lowercase()) {
            return Err(format!(
                "'{}' ({}) cannot fit in '{}' ({} hardpoint).",
                comp.name, comp.category, slot.label, slot.category
            ));
        }

        if slot.exact_size_only || !matches!(comp.category.as_str(), "WeaponGun" | "Missile" | "MissileLauncher") {
            if comp.size != slot.max_size {
                return Err(format!(
                    "Slot '{}' requires EXACT Size {} {}, but '{}' is Size {}.",
                    slot.label, slot.max_size, slot.category, comp.name, comp.size
                ));
            }
        } else if comp.size < slot.min_size || comp.size > slot.max_size {
            return Err(format!(
                "Slot '{}' supports Size {} up to Size {}, but '{}' is Size {}.",
                slot.label, slot.min_size, slot.max_size, comp.name, comp.size
            ));
        }

        Ok((slot.clone(), comp))
    }

    pub fn validate_and_apply_swap(
        &self,
        store: &MemoryStore,
        spec: &ShipSpec,
        slot_id: &str,
        item_query: &str,
    ) -> Result<ShipComponent, String> {
        let (slot, comp) = self.validate_slot_component(spec, slot_id, item_query)?;
        if let Ok(json_str) = serde_json::to_string(&comp) {
            store.set_custom_loadout_slot(&spec.slug, &slot.group_id, &comp.uuid, &json_str);
        }
        Ok(comp)
    }

    pub fn validate_and_save_installed(
        &self,
        store: &MemoryStore,
        spec: &ShipSpec,
        slot_id: &str,
        item_query: &str,
    ) -> Result<ShipComponent, String> {
        let (slot, comp) = self.validate_slot_component(spec, slot_id, item_query)?;
        if let Ok(json_str) = serde_json::to_string(&comp) {
            store.set_installed_profile_slot(&spec.slug, &spec.name, &slot.group_id, &comp.uuid, &json_str);
        }
        Ok(comp)
    }

    pub fn recommend_upgrade_planets(&self, spec: &ShipSpec, current_planet: &str) -> Value {
        let mut planet_hits: HashMap<String, (usize, HashSet<String>, Vec<Value>)> = HashMap::new();
        let mut upgrade_highlights = Vec::new();
        let cur_pl = normalize_planet_name(current_planet);

        for slot in &spec.slot_groups {
            if let Some(ref upg) = slot.best_upgrade {
                let note = slot.upgrade_note.clone();
                let best_shop = upg.shops.first().cloned();
                upgrade_highlights.push(json!({
                    "slot_group": slot.group_id,
                    "slot_label": slot.label,
                    "count": slot.count,
                    "current_item": slot.equipped_item.as_ref().map(|c| c.name.as_str()).unwrap_or("Empty"),
                    "recommended_item": upg.name,
                    "size": upg.size,
                    "unit_price_auec": upg.lowest_price_auec,
                    "total_price_auec": upg.lowest_price_auec * slot.count as i64,
                    "note": note,
                    "best_shop": best_shop,
                }));

                for sh in &upg.shops {
                    if sh.planet.is_empty() {
                        continue;
                    }
                    let entry = planet_hits
                        .entry(sh.planet.clone())
                        .or_insert_with(|| (0, HashSet::new(), Vec::new()));
                    entry.0 += 1;
                    entry.1.insert(sh.terminal_name.clone());
                    entry.2.push(json!({
                        "slot_group": slot.group_id,
                        "item": upg.name,
                        "shop": sh.terminal_name,
                        "price_auec": sh.price_auec,
                    }));
                }
            }
        }

        let mut ranked_planets: Vec<Value> = planet_hits
            .into_iter()
            .map(|(planet, (upgrade_count, shops, items))| {
                let mut shop_list: Vec<String> = shops.into_iter().collect();
                shop_list.sort();
                json!({
                    "planet": planet,
                    "is_current_planet": !cur_pl.is_empty() && planet.eq_ignore_ascii_case(&cur_pl),
                    "upgrade_count": upgrade_count,
                    "shops": shop_list,
                    "items": items,
                })
            })
            .collect();
        ranked_planets.sort_by(|a, b| {
            b["upgrade_count"]
                .as_i64()
                .unwrap_or(0)
                .cmp(&a["upgrade_count"].as_i64().unwrap_or(0))
        });

        json!({
            "ship_name": spec.name,
            "current_planet": cur_pl,
            "recommended_planets": ranked_planets,
            "upgrade_highlights": upgrade_highlights,
        })
    }

    pub fn build_prompt_summary(&self, store: &MemoryStore, ship_name: &str, planet: &str) -> String {
        let owned_ships = store.list_hangar_ships();
        let effective_query = if !ship_name.trim().is_empty() {
            ship_name.trim().to_string()
        } else {
            owned_ships
                .iter()
                .find(|h| h["status"] == "ACTIVE")
                .and_then(|h| h["ship_name"].as_str())
                .unwrap_or("")
                .to_string()
        };
        let spec_opt = if effective_query.is_empty() {
            None
        } else {
            self.resolve_ship_if_known_offline(store, &effective_query, planet)
        };
        let hangar_txt = if owned_ships.is_empty() {
            "No ships registered in My Hangar yet (pilot can say what ship they are in, say 'add my <Ship>', or board in-game).".to_string()
        } else {
            owned_ships
                .iter()
                .map(|h| {
                    let nm = h["ship_name"].as_str().unwrap_or("Unknown");
                    let st = h["status"].as_str().unwrap_or("STORED");
                    let claimed = h["claimed"].as_bool().unwrap_or(true);
                    let loc = h["location"].as_str().unwrap_or("");
                    let dzone = h["destroyed_zone"].as_str().unwrap_or("");
                    let dreason = h["destroyed_reason"].as_str().unwrap_or("");
                    let age_s = h["destroyed_age_sec"].as_f64().unwrap_or(0.0);
                    let cfmt = h["claim_formatted"].as_str().unwrap_or("");
                    let custom_n = h["slots_modified"].as_i64().unwrap_or(0);
                    let schema = h["hardpoint_summary"].as_str().unwrap_or("");
                    let status_desc = match st {
                        "DESTROYED" => {
                            let age_txt = if age_s >= 60.0 {
                                format!(" {:.0}m ago", age_s / 60.0)
                            } else if age_s >= 1.0 {
                                format!(" {:.0}s ago", age_s)
                            } else {
                                String::new()
                            };
                            let where_d = if dzone.is_empty() { "unknown zone".to_string() } else { dzone.to_string() };
                            let why = if dreason.is_empty() { String::new() } else { format!(" ({dreason})") };
                            format!(
                                "DESTROYED @ {where_d}{age_txt}{why} — {}",
                                if claimed { "CLAIMED" } else { "NOT CLAIMED YET" }
                            )
                        }
                        "CLAIMING" => format!("CLAIMING (ASOP timer {cfmt})"),
                        "ACTIVE" => format!("ACTIVE{}", if loc.is_empty() { String::new() } else { format!(" @ {loc}") }),
                        _ => format!("{st}{}", if loc.is_empty() { String::new() } else { format!(" @ {loc}") }),
                    };
                    let fit_note = if custom_n > 0 { format!(" | {custom_n} fitted") } else { String::new() };
                    let env_note = if schema.is_empty() { String::new() } else { format!(" | Ports: {schema}") };
                    format!("- {nm}: [{status_desc}{fit_note}{env_note}]")
                })
                .collect::<Vec<_>>()
                .join("\n")
        };

        let cart = store.list_shopping_items(false);
        let cart_txt = if cart.is_empty() {
            "Empty".to_string()
        } else {
            let total: i64 = cart.iter().map(|i| i["total_price_auec"].as_i64().unwrap_or(0)).sum();
            let planets: Vec<String> = cart
                .iter()
                .filter_map(|i| i["planet"].as_str().map(str::to_string))
                .collect::<HashSet<_>>()
                .into_iter()
                .collect();
            format!("{} items (~{} aUEC @ {})", cart.len(), total, planets.join(", "))
        };
        let cur_pl = if planet.trim().is_empty() { "Stanton" } else { planet.trim() };

        let Some(spec) = spec_opt else {
            return format!(
                "Focused Ship: NONE SELECTED (no default ship is configured and Game.log has not detected a vessel yet — NEVER assume a ship; ask the pilot which ship they fly or wait for them to name it). | Planet: {cur_pl}\n\
                Owned Hangar Fleet Status (AUTHORITATIVE):\n{hangar_txt}\n\
                Shopping List: {cart_txt}"
            );
        };

        let slots_txt: Vec<String> = spec
            .slot_groups
            .iter()
            .map(|g| {
                let item = g
                    .equipped_item
                    .as_ref()
                    .map(|c| c.name.as_str())
                    .unwrap_or("Empty");
                let tag = if g.has_planned_swap {
                    "[PLAN*]"
                } else if g.has_custom_installed {
                    "[MY_FIT]"
                } else {
                    ""
                };
                let sz_tag = if g.exact_size_only {
                    format!("=S{} EXACT", g.max_size)
                } else if g.min_size < g.max_size {
                    format!("S{}..{}", g.min_size, g.max_size)
                } else {
                    format!("<=S{}", g.max_size)
                };
                format!("{}({}× {}): {}{}", g.group_id, g.count, sz_tag, item, tag)
            })
            .collect();

        let pip_txt = spec
            .current_totals
            .pip_mismatch_warning
            .as_ref()
            .map(|w| format!(" | PIP WARNING: {w}"))
            .unwrap_or_default();
        format!(
            "Focused Ship: {} | Planet: {} | Hardpoints: {} | Burst/Sustained DPS: {:.0}/{:.0} | Alpha: {:.0} | Shield: {:.0} HP | QT: {:.1} Mm/s ({:.0} GM max) | P/Y/R: {:.0}/{:.0}/{:.0} | EM/IR: {:.0}/{:.0}{}\n\
            Loadout ({} owned fit slots, {} planned previews): {}\n\
            Owned Hangar Fleet Status (AUTHORITATIVE):\n{}\n\
            Shopping List: {}",
            spec.name,
            cur_pl,
            format_hardpoint_envelope(&spec),
            spec.current_totals.total_burst_dps,
            spec.current_totals.total_sustained_dps,
            spec.current_totals.total_alpha_damage,
            spec.current_totals.shield_hp,
            spec.current_totals.qt_speed_mms,
            spec.current_totals.qt_max_range_gm,
            spec.pitch_deg_s,
            spec.yaw_deg_s,
            spec.roll_deg_s,
            spec.current_totals.em_signature,
            spec.current_totals.ir_signature,
            pip_txt,
            spec.installed_slots,
            spec.planned_slots,
            slots_txt.join(", "),
            hangar_txt,
            cart_txt
        )
    }

    /// Concise combat & defense loadout digest used to synchronize equipped guns,
    /// missile racks, shields, and chassis class over E2E party telemetry packets.
    pub fn summarize_ship_combat_loadout(
        &self,
        store: &MemoryStore,
        ship_name: &str,
        planet: &str,
    ) -> (String, String, String, String, u16) {
        let trimmed = ship_name.trim();
        if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("On Foot / Unknown") {
            return (String::new(), String::new(), String::new(), String::new(), 0);
        }
        let Some(spec) = self.resolve_ship_if_known_offline(store, trimmed, planet) else {
            return (String::new(), String::new(), String::new(), String::new(), 0);
        };

        let mut guns = Vec::new();
        let mut missiles = Vec::new();
        let mut shields = Vec::new();
        let mut total_missiles: u16 = 0;

        for slot in &spec.slot_groups {
            let cat = slot.category.to_lowercase();
            let comp_name = slot
                .equipped_item
                .as_ref()
                .map(|c| c.name.as_str())
                .unwrap_or("Empty");
            if cat.contains("weapon") || cat.contains("turret") {
                guns.push(format!("{}x {} (S{})", slot.count, comp_name, slot.max_size));
            } else if cat.contains("missile") {
                let qty = slot.count.max(1) as u16;
                total_missiles = total_missiles.saturating_add(qty);
                missiles.push(format!("{}x {} (S{})", slot.count, comp_name, slot.max_size));
            } else if cat.contains("shield") {
                shields.push(format!("{}x {} (S{})", slot.count, comp_name, slot.max_size));
            }
        }

        let clip = |v: Vec<String>, fallback: &str, max_len: usize| -> String {
            let joined = if v.is_empty() {
                fallback.to_string()
            } else {
                v.join(" + ")
            };
            joined.chars().take(max_len).collect()
        };

        (
            spec.class_name,
            clip(guns, "Unarmed / Utility", 136),
            clip(missiles, "No missile racks", 116),
            clip(shields, "Standard shield", 76),
            total_missiles.min(512),
        )
    }
}

pub fn clean_component_query(raw: &str) -> String {
    let mut s = raw.trim().to_lowercase();
    for art in ["an ", "a ", "the ", "my "] {
        if let Some(rest) = s.strip_prefix(art) {
            s = rest.trim().to_string();
        }
    }
    for (plur, sing) in [
        ("cannons", "cannon"),
        ("repeaters", "repeater"),
        ("gatlings", "gatling"),
        ("missiles", "missile"),
        ("lasers", "laser"),
        ("coolers", "cooler"),
        ("shields", "shield"),
        ("drives", "drive"),
        ("plants", "plant"),
        ("radars", "radar"),
        ("heads", "head"),
        ("modules", "module"),
        ("generators", "generator"),
        ("guns", "gun"),
        ("weapons", "weapon"),
    ] {
        if let Some(prefix) = s.strip_suffix(plur) {
            if prefix.is_empty() || prefix.ends_with(' ') {
                s = format!("{prefix}{sing}");
            }
        }
    }
    for suffix in [
        " shield generator",
        " quantum drive",
        " qt drive",
        " power plant",
        " mining head",
        " shield",
        " drive",
        " cooler",
        " generator",
        " radar",
        " rack",
        " module",
        " gun",
        " weapon",
    ] {
        if let Some(stripped) = s.strip_suffix(suffix) {
            let candidate = stripped.trim();
            if candidate.len() >= 2 {
                s = candidate.to_string();
            }
        }
    }
    s
}

pub fn canonical_comp_key(cat: &str, size: i64, name: &str) -> String {
    let mut s = name.to_lowercase();
    for (from, to) in [
        ("mk1", "mark1"),
        ("mk2", "mark2"),
        ("mk3", "mark3"),
        ("mk 1", "mark1"),
        ("mk 2", "mark2"),
        ("mk 3", "mark3"),
        ("mark 1", "mark1"),
        ("mark 2", "mark2"),
        ("mark 3", "mark3"),
        ("laser cannon", "cannon"),
        ("laser repeater", "repeater"),
        ("ballistic gatling", "gatling"),
    ] {
        s = s.replace(from, to);
    }
    let clean: String = s.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    let trimmed = clean
        .strip_suffix("cannon")
        .or_else(|| clean.strip_suffix("repeater"))
        .or_else(|| clean.strip_suffix("gatling"))
        .unwrap_or(&clean);
    format!("{}::{size}::{trimmed}", cat.to_lowercase())
}

pub fn pick_best_shop(comp: &ShipComponent, preferred_planet: &str) -> (String, String, i64) {
    let pl = normalize_planet_name(preferred_planet);
    if !pl.is_empty() {
        if let Some(s) = comp.shops.iter().find(|s| s.planet.eq_ignore_ascii_case(&pl)) {
            return (s.planet.clone(), s.terminal_name.clone(), s.price_auec);
        }
    }
    if let Some(s) = comp.shops.iter().min_by_key(|s| if s.price_auec > 0 { s.price_auec } else { i64::MAX }) {
        return (s.planet.clone(), s.terminal_name.clone(), s.price_auec);
    }
    ("Stanton".to_string(), "CenterMass / Cousin Crows".to_string(), comp.lowest_price_auec)
}

pub fn extract_hull_query(raw: &str) -> String {
    let trimmed = raw.trim();
    if let (Some(open), Some(close)) = (trimmed.rfind('('), trimmed.rfind(')')) {
        if close > open + 2 {
            if let Some(inner) = trimmed.get(open + 1..close) {
                return inner.trim().to_string();
            }
        }
    }
    trimmed.to_string()
}

pub fn normalize_planet_name(raw: &str) -> String {
    let low = raw.trim().to_lowercase();
    if low.is_empty() || low == "all" || low == "any" || low == "stanton" {
        return String::new();
    }
    if low.contains("crusader") || low.contains("orison") || low.contains("yela") || low.contains("daymar") || low.contains("cellin") || low.contains("grim") || low.contains("seraphim") || low.starts_with("cru-") {
        return "Crusader".to_string();
    }
    if low.contains("hurston") || low.contains("lorville") || low.contains("everus") || low.contains("aberdeen") || low.contains("arial") || low.contains("magda") || low.contains("ita") || low.starts_with("hur-") {
        return "Hurston".to_string();
    }
    if low.contains("arccorp") || low.contains("area18") || low.contains("area 18") || low.contains("baijini") || low.contains("lyria") || low.contains("wala") || low.starts_with("arc-") {
        return "ArcCorp".to_string();
    }
    if low.contains("microtech") || low.contains("new babbage") || low.contains("tressler") || low.contains("calliope") || low.contains("clio") || low.contains("euterpe") || low.starts_with("mic-") {
        return "MicroTech".to_string();
    }
    if low.contains("pyro") || low.contains("checkmate") || low.contains("orbituary") || low.contains("ruin") || low.contains("bloom") || low.contains("monox") || low.contains("terminus") {
        return "Pyro".to_string();
    }
    if low.contains("nyx") || low.contains("levski") {
        return "Nyx".to_string();
    }
    raw.trim().to_string()
}

fn infer_planet_and_location(loc_name: &str, parent_name: &str, terminal_name: &str) -> (String, String) {
    for candidate in [parent_name, loc_name, terminal_name] {
        let p = normalize_planet_name(candidate);
        if !p.is_empty() {
            return (p, if loc_name.is_empty() { terminal_name.to_string() } else { loc_name.to_string() });
        }
    }
    ("Stanton".to_string(), if loc_name.is_empty() { terminal_name.to_string() } else { loc_name.to_string() })
}

fn infer_chassis_archetype(name: &str, len: f32, wid: f32, cargo: f64) -> String {
    let low = name.to_lowercase();
    if low.contains("zeus") || low.contains("polaris") || low.contains("perseus") || low.contains("galaxy") || low.contains("eclipse") || low.contains("scorpius") || low.contains("ares") || low.contains("spirit") || low.contains("apollo") {
        return "delta_wedge".to_string();
    }
    if low.contains("cutlass") || low.contains("vanguard") || low.contains("lightning") || low.contains("f8c") || low.contains("retaliator") || low.contains("prowler") {
        return "twin_boom".to_string();
    }
    if low.contains("corsair") || low.contains("herald") || low.contains("mercury") || low.contains("star runner") {
        return "asym_corsair".to_string();
    }
    if low.contains("constellation") || low.contains("carrack") || low.contains("hammerhead") || low.contains("reclaimer") || low.contains("redeemer") || low.contains("valkyrie") || low.contains("idris") || low.contains("600i") || low.contains("890") {
        return "heavy_corvette".to_string();
    }
    if low.contains("prospector") || low.contains("mole") || low.contains("vulture") || low.contains("c2") || low.contains("m2") || low.contains("a2") || low.contains("hull") || low.contains("caterpillar") || low.contains("freelancer") || low.contains("raft") || low.contains("starlancer") || cargo >= 64.0 {
        return "industrial_hauler".to_string();
    }
    if len > 55.0 && wid < len * 0.7 {
        return "heavy_corvette".to_string();
    }
    "sleek_fighter".to_string()
}

fn parse_scw_component(cat: &str, row: &Value) -> Option<ShipComponent> {
    let name = row["name"].as_str()?.trim().to_string();
    if name.is_empty() || name.contains("PLACEHOLDER") || name.contains("<=") {
        return None;
    }
    let uuid = row["uuid"].as_str()?.to_string();
    let slug = row["slug"].as_str().unwrap_or(&uuid).to_string();
    let size = row["size"].as_i64().unwrap_or(1);
    if size <= 0 {
        return None;
    }
    let grade = row["grade"].as_str().unwrap_or("C").to_string();
    let class_name = row["class"].as_str().unwrap_or("Standard").to_string();
    let manufacturer = row["manufacturer"]["name"].as_str().unwrap_or("Unknown").to_string();

    let mut sub_type = row["sub_type"].as_str().unwrap_or(cat).to_string();
    let mut stats = ComponentStats::default();

    match cat {
        "WeaponGun" => {
            let vw = &row["vehicle_weapon"];
            if !vw.is_object() {
                return None;
            }
            if let Some(wt) = vw["type"].as_str().filter(|s| !s.trim().is_empty()) {
                sub_type = wt.to_string();
            }
            let st_low = sub_type.to_lowercase();
            if st_low.contains("tractor") || st_low.contains("salvage") || st_low.contains("mining") || name.to_lowercase().contains("tractor") {
                return None;
            }
            stats.burst_dps = vw["damage"]["burst"].as_f64().unwrap_or(0.0);
            stats.sustained_dps = vw["damage"]["sustained_60s"].as_f64().unwrap_or(0.0);
            stats.alpha_damage = vw["damage"]["alpha_total"].as_f64().or_else(|| vw["damage_per_shot"].as_f64()).unwrap_or(0.0);
            stats.rpm = vw["rpm"].as_f64().unwrap_or(0.0);
            stats.range_m = vw["range"].as_f64().unwrap_or(0.0);
            stats.ammo_capacity = vw["capacity"].as_i64().unwrap_or(0);
            stats.projectile_speed = vw["ammunition"]["speed"].as_f64().unwrap_or(0.0);
            if stats.burst_dps <= 0.1 && stats.alpha_damage <= 0.1 {
                return None;
            }
        }
        "Shield" => {
            let sh = &row["shield"];
            stats.shield_hp = sh["max_shield_health"].as_f64().or_else(|| sh["max_health"].as_f64()).unwrap_or(0.0);
            stats.shield_regen = sh["max_shield_regen"].as_f64().or_else(|| sh["regen_rate"].as_f64()).unwrap_or(0.0);
            stats.downed_delay_s = sh["regen_delay"]["downed"].as_f64().unwrap_or(0.0);
            sub_type = format!("{} Grade {}", class_name, grade);
            if stats.shield_hp <= 1.0 {
                return None;
            }
        }
        "QuantumDrive" => {
            let qd = &row["quantum_drive"];
            let raw_spd = qd["standard_jump"]["drive_speed"].as_f64().unwrap_or(0.0);
            stats.qt_speed_mms = if raw_spd > 10000.0 { raw_spd / 1_000_000.0 } else { raw_spd };
            stats.qt_spool_s = qd["standard_jump"]["spool_up_time"].as_f64().unwrap_or(0.0);
            stats.qt_fuel_scu_gm = qd["fuel_consumption_scu_per_gm"].as_f64().unwrap_or(0.0);
            stats.travel_10gm_s = qd["travel_time_10gm"]["seconds"].as_f64().unwrap_or(0.0);
            sub_type = format!("{} Grade {}", class_name, grade);
            if stats.qt_speed_mms <= 1.0 {
                return None;
            }
        }
        "PowerPlant" => {
            let pp = &row["power_plant"];
            stats.power_gen = pp["power_segment_generation"].as_i64().unwrap_or(0);
            if stats.power_gen == 0 {
                stats.power_gen = (size * 8) + grade_bonus(&grade);
            }
            sub_type = format!("{} Grade {}", class_name, grade);
        }
        "Cooler" => {
            let cl = &row["cooler"];
            stats.cooling_gen = cl["coolant_segment_generation"].as_i64().unwrap_or(0);
            if stats.cooling_gen == 0 {
                stats.cooling_gen = (size * 10) + grade_bonus(&grade);
            }
            sub_type = format!("{} Grade {}", class_name, grade);
        }
        "Missile" => {
            let ms = &row["missile"];
            stats.missile_damage = ms["damage_total"].as_f64().unwrap_or(0.0);
            stats.missile_signal = ms["signal_type"].as_str().unwrap_or("IR").to_string();
            stats.missile_lock_s = ms["lock_time"].as_f64().unwrap_or(1.5);
            stats.projectile_speed = ms["speed"].as_f64().unwrap_or(500.0);
            stats.range_m = ms["lock_range_max"].as_f64().unwrap_or(10000.0);
            sub_type = format!("{} Missile S{size}", stats.missile_signal);
            if stats.missile_damage <= 1.0 {
                return None;
            }
        }
        "MissileLauncher" => {
            let ports_cnt = row["ports"].as_array().map_or(1, Vec::len).max(1);
            sub_type = format!("Missile Rack ({ports_cnt}×)");
        }
        "WeaponMining" => {
            let ml = &row["mining_laser"];
            stats.mining_power = ml["power_transfer"].as_f64().or_else(|| ml["laser_power"]["max"].as_f64()).unwrap_or(0.0);
            stats.mining_range_m = ml["optimal_range"].as_f64().unwrap_or(60.0);
            stats.mining_resistance_mod = ml["modifier_map"]["resistance"].as_f64().unwrap_or(0.0);
            stats.mining_instability_mod = ml["modifier_map"]["laser_instability"].as_f64().unwrap_or(0.0);
            sub_type = "Mining Laser".to_string();
        }
        "SalvageModifier" => {
            sub_type = "Salvage Scraper".to_string();
        }
        "JumpDrive" => {
            sub_type = format!("Jump Module S{size}");
        }
        "Radar" => {
            let st_str = row["sub_type"].as_str().unwrap_or("Radar");
            sub_type = if st_str == "UNDEFINED" { format!("Radar S{size}") } else { st_str.to_string() };
        }
        _ => {}
    }
    stats.power_draw = row["resource_network"]["usage"]["power"]["max"].as_f64().unwrap_or(0.0);
    stats.em_sig = row["emission"]["em_max"].as_f64().unwrap_or(0.0);
    stats.ir_sig = row["emission"]["ir"].as_f64().unwrap_or(0.0);

    let mut shops = Vec::new();
    let mut seen_terms = HashSet::new();
    if let Some(purchases) = row["uex_prices"]["purchase"].as_array() {
        for p in purchases {
            let price = p["price_buy"].as_f64().unwrap_or(0.0).round() as i64;
            if price <= 0 {
                continue;
            }
            let tid = p["terminal_id"].as_i64().unwrap_or(0);
            let tname = p["terminal_name"].as_str().unwrap_or("Ship Store").to_string();
            let loc_name = p["starmap_location"]["name"].as_str().unwrap_or("").to_string();
            let parent_name = p["starmap_location"]["parent_name"].as_str().unwrap_or("").to_string();
            let sys_name = p["starmap_location"]["star_system_name"].as_str().unwrap_or("Stanton").to_string();
            let (planet, location_name) = infer_planet_and_location(&loc_name, &parent_name, &tname);
            let key = format!("{planet}::{tname}");
            if seen_terms.insert(key) {
                shops.push(ShopListing {
                    terminal_id: tid,
                    terminal_name: tname,
                    location_name,
                    planet,
                    system: sys_name,
                    price_auec: price,
                });
            }
        }
    }
    shops.sort_by_key(|s| s.price_auec);
    let lowest_price_auec = shops.iter().map(|s| s.price_auec).filter(|&p| p > 0).min().unwrap_or(0);

    Some(ShipComponent {
        uuid,
        slug,
        name,
        category: cat.to_string(),
        sub_type,
        size,
        grade,
        class_name,
        manufacturer,
        stats,
        shops,
        lowest_price_auec,
    })
}

fn grade_bonus(g: &str) -> i64 {
    match g.trim().to_uppercase().as_str() {
        "A" => 6,
        "B" => 4,
        "C" => 2,
        _ => 1,
    }
}

pub fn format_hardpoint_envelope(spec: &ShipSpec) -> String {
    spec.slot_groups
        .iter()
        .map(|s| {
            let sz = if s.exact_size_only {
                format!("=S{} exact", s.max_size)
            } else if s.min_size < s.max_size {
                format!("S{}..S{}", s.min_size, s.max_size)
            } else {
                format!("<=S{}", s.max_size)
            };
            format!("{}({}× {})", s.label, s.count, sz)
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn special_edition_penalty(slug: &str, q_low: &str) -> usize {
    let sl = slug.to_lowercase();
    let markers = [
        "-bis", "bis29", "-exec", "-collector", "-wikelo", "-citizencon", "-best-in-show",
        "-emerald", "-carbon", "-talus", "-pirate", "-showdown", "-foundation", "-invictus",
    ];
    let q_asks_special = ["bis", "exec", "wikelo", "collector", "pirate", "emerald", "carbon", "talus", "showdown"]
        .iter()
        .any(|k| q_low.contains(k));
    if !q_asks_special && markers.iter().any(|m| sl.contains(m)) {
        1
    } else {
        0
    }
}

pub(crate) fn find_slug_in_vehicle_index(idx: &[Value], q_low: &str) -> Option<String> {
    if q_low.is_empty() {
        return None;
    }
    if let Some(exact) = idx
        .iter()
        .filter(|v| {
            let slug = v["slug"].as_str().unwrap_or("").to_lowercase();
            let name = v["name"].as_str().unwrap_or("").to_lowercase();
            let cls = v["class_name"].as_str().unwrap_or("").to_lowercase();
            slug == q_low || name == q_low || cls == q_low
        })
        .min_by_key(|v| {
            let sl = v["slug"].as_str().unwrap_or("");
            (special_edition_penalty(sl, q_low), sl.len())
        })
    {
        return exact["slug"].as_str().map(str::to_string);
    }
    let tokens: Vec<&str> = q_low.split(|c: char| !c.is_alphanumeric()).filter(|t| t.len() >= 2).collect();
    if tokens.is_empty() {
        return None;
    }
    if let Some(exact_tok_hit) = idx
        .iter()
        .filter(|v| {
            let nl = v["name"].as_str().unwrap_or("").to_lowercase();
            let sl = v["slug"].as_str().unwrap_or("").to_lowercase();
            tokens.iter().all(|t| nl.contains(t) || sl.contains(t))
        })
        .min_by_key(|v| {
            let sl = v["slug"].as_str().unwrap_or("");
            (special_edition_penalty(sl, q_low), v["name"].as_str().map(str::len).unwrap_or(999), sl.len())
        })
        .and_then(|v| v["slug"].as_str().map(str::to_string))
    {
        return Some(exact_tok_hit);
    }
    idx.iter()
        .filter_map(|v| {
            let nl = v["name"].as_str().unwrap_or("");
            let sl = v["slug"].as_str().unwrap_or("");
            score_ship_match(&tokens, nl, sl)
                .map(|sc| ((special_edition_penalty(sl, q_low), sc, sl.len()), sl.to_string()))
        })
        .min_by_key(|(k, _)| *k)
        .map(|(_, sl)| sl)
}

struct RawPortLeaf {
    group_id: String,
    label: String,
    category: String,
    min_size: i64,
    max_size: i64,
    exact_size_only: bool,
    equipped_uuid: Option<String>,
    equipped_name: Option<String>,
    inline_item: Option<ShipComponent>,
}

fn collect_port_leaves(ports: &[Value], path: &str, depth: usize, out: &mut Vec<RawPortLeaf>) {
    if depth > 4 {
        return;
    }
    for port in ports {
        let pname = port["name"].as_str().unwrap_or("").to_lowercase();
        if ["weapon_rack", "tractor", "display", "screen", "seat", "mfd", "fueltank", "battery", "controller", "regen", "door", "camera", "access", "computer", "fire_extinguisher"]
            .iter()
            .any(|skip| pname.contains(skip))
        {
            continue;
        }

        let ptype = port["type"].as_str().unwrap_or("");
        let eq = &port["equipped_item"];
        let eq_type = eq["type"].as_str().unwrap_or("");
        let effective_type = if ptype.is_empty() || ptype == "/" { eq_type } else { ptype };
        let combined_path = if path.is_empty() { pname.clone() } else { format!("{path}.{pname}") };

        // Terminal equipment leaves (like WeaponGun carrying WeaponAttachment barrels) must emit directly, NOT recurse into attachments
        let is_terminal_leaf = matches!(
            effective_type,
            "WeaponGun"
                | "Shield"
                | "QuantumDrive"
                | "PowerPlant"
                | "Cooler"
                | "Missile"
                | "WeaponMining"
                | "SalvageModifier"
        );

        let children = port["ports"].as_array();
        if !is_terminal_leaf {
            if let Some(ch) = children.filter(|c| !c.is_empty()) {
                let has_equipment_child = ch.iter().any(|c| {
                    let ct = c["type"].as_str().unwrap_or("");
                    let et = c["equipped_item"]["type"].as_str().unwrap_or("");
                    let is_eq_type = |t: &str| {
                        matches!(
                            t,
                            "WeaponGun"
                                | "WeaponMining"
                                | "SalvageModifier"
                                | "SalvageHead"
                                | "Missile"
                                | "MissileLauncher"
                                | "Turret"
                                | "TurretBase"
                                | "UtilityTurret"
                                | "ToolArm"
                        )
                    };
                    is_eq_type(ct) || is_eq_type(et)
                });
                if has_equipment_child
                    || matches!(
                        effective_type,
                        "Turret" | "TurretBase" | "UtilityTurret" | "ToolArm" | "SalvageHead" | "MissileLauncher"
                    )
                {
                    collect_port_leaves(ch, &combined_path, depth + 1, out);
                    continue;
                }
            }
        }

        let mapped_cat = match effective_type {
            "WeaponGun" => "WeaponGun",
            "Shield" => "Shield",
            "QuantumDrive" => "QuantumDrive",
            "PowerPlant" => "PowerPlant",
            "Cooler" => "Cooler",
            "Missile" => "Missile",
            "MissileLauncher" => "Missile",
            "WeaponMining" => "WeaponMining",
            "SalvageModifier" => {
                if eq["name"].as_str().map_or(false, |n| n.to_lowercase().contains("tractor")) {
                    continue;
                }
                "SalvageModifier"
            }
            "Turret" => {
                // Leaf gimbal or remote turret gun mount with no nested WeaponGun child
                if combined_path.contains("gun") || combined_path.contains("weapon") || combined_path.contains("turret") {
                    "WeaponGun"
                } else {
                    continue;
                }
            }
            _ => continue,
        };

        let max_size = port["sizes"]["max"]
            .as_i64()
            .or_else(|| eq["size"].as_i64())
            .unwrap_or(1)
            .max(1);
        let exact_size_only = is_exact_size_category(mapped_cat);
        let min_size = if exact_size_only { max_size } else { 1 };
        let (group_id, label) = classify_port_group(mapped_cat, &combined_path);
        let eq_uuid = port["equipped_item_uuid"]
            .as_str()
            .or_else(|| eq["uuid"].as_str())
            .map(str::to_string);
        let eq_name = eq["name"].as_str().map(str::to_string);
        let inline_item = if eq.is_object() && mapped_cat != "Turret" && eq["type"].as_str() == Some(mapped_cat) {
            parse_scw_component(mapped_cat, eq)
        } else {
            None
        };

        out.push(RawPortLeaf {
            group_id,
            label,
            category: mapped_cat.to_string(),
            min_size,
            max_size,
            exact_size_only,
            equipped_uuid: eq_uuid,
            equipped_name: eq_name,
            inline_item,
        });
    }
}

fn classify_port_group(cat: &str, path: &str) -> (String, String) {
    match cat {
        "WeaponGun" => {
            if path.contains("turret") {
                ("turret_guns".into(), "Turret Hardpoints".into())
            } else if path.contains("nose") || path.contains("chin") || path.contains("front") {
                ("nose_guns".into(), "Nose Weapons".into())
            } else if path.contains("wing") {
                ("wing_guns".into(), "Wing Weapons".into())
            } else {
                ("pilot_guns".into(), "Main Weapons".into())
            }
        }
        "Shield" => ("shields".into(), "Shield Generators".into()),
        "QuantumDrive" => ("quantum_drive".into(), "Quantum Drive".into()),
        "PowerPlant" => ("power_plants".into(), "Power Plants".into()),
        "Cooler" => ("coolers".into(), "Coolers".into()),
        "Missile" => ("missiles".into(), "Missile Racks".into()),
        "WeaponMining" => ("mining_lasers".into(), "Mining Lasers".into()),
        "SalvageModifier" => ("salvage_heads".into(), "Salvage Scrapers".into()),
        _ => (cat.to_lowercase(), cat.to_string()),
    }
}

fn anchor_for_group(group_id: &str) -> ([f32; 3], &'static str, i32) {
    match group_id {
        "nose_guns" => ([0.0, 0.04, 2.25], "left", 1),
        "pilot_guns" => ([-1.35, 0.06, 1.35], "left", 2),
        "wing_guns" => ([-2.35, 0.05, 0.12], "left", 3),
        "missiles" => ([-1.65, -0.06, 0.65], "left", 4),
        "mining_lasers" => ([0.0, -0.18, 2.35], "left", 4),
        "salvage_heads" => ([0.0, -0.18, 2.35], "left", 4),
        "shields" => ([-0.95, 0.38, -0.85], "left", 5),
        "turret_guns" => ([0.45, 0.62, -0.35], "right", 6),
        "quantum_drive" => ([0.0, 0.24, -1.78], "right", 7),
        "power_plants" => ([1.05, 0.08, -1.15], "right", 8),
        "coolers" => ([1.45, -0.14, -0.25], "right", 9),
        _ => ([0.9, 0.2, 0.0], "right", 10),
    }
}

fn finalize_slot_groups(
    grouped: HashMap<String, (String, String, i64, i64, bool, Option<ShipComponent>)>,
    counts: HashMap<String, usize>,
) -> Vec<ShipHardpointSlot> {
    let mut list: Vec<(i32, ShipHardpointSlot)> = grouped
        .into_iter()
        .map(|(gid, (label, category, min_size, max_size, exact_size_only, stock))| {
            let cnt = *counts.get(&gid).unwrap_or(&1);
            let (anchor_3d, side, order) = anchor_for_group(&gid);
            let eq = stock.clone();
            (
                order,
                ShipHardpointSlot {
                    group_id: gid,
                    label,
                    category,
                    count: cnt,
                    min_size,
                    max_size,
                    exact_size_only,
                    anchor_3d,
                    callout_side: side.to_string(),
                    stock_item: stock.clone(),
                    installed_item: stock,
                    has_custom_installed: false,
                    has_planned_swap: false,
                    equipped_item: eq,
                    modified: false,
                    best_upgrade: None,
                    local_upgrade: None,
                    upgrade_note: String::new(),
                },
            )
        })
        .collect();
    list.sort_by_key(|(ord, _)| *ord);
    list.into_iter().map(|(_, s)| s).collect()
}

pub fn category_matches(comp_cat: &str, filter_low: &str) -> bool {
    if filter_low.is_empty() || filter_low == "all" {
        return true;
    }
    let cc = comp_cat.to_lowercase();
    if cc == filter_low {
        return true;
    }
    if filter_low.contains("mining") {
        return cc == "weaponmining";
    }
    if filter_low.contains("salvage") {
        return cc == "salvagemodifier";
    }
    if filter_low.contains("missile") {
        return cc == "missile" || cc == "missilelauncher";
    }
    if filter_low == "utility" {
        return cc == "weaponmining" || cc == "salvagemodifier" || cc == "jumpdrive" || cc == "radar";
    }
    if filter_low.contains("shield") {
        return cc == "shield";
    }
    if filter_low.contains("quantum") || filter_low == "qt" {
        return cc == "quantumdrive";
    }
    if filter_low.contains("power") {
        return cc == "powerplant";
    }
    if filter_low.contains("cool") {
        return cc == "cooler";
    }
    if filter_low.contains("radar") {
        return cc == "radar";
    }
    if filter_low.contains("jump") {
        return cc == "jumpdrive";
    }
    if filter_low.contains("gun")
        || filter_low == "weapon"
        || filter_low == "weapons"
        || filter_low.contains("cannon")
        || filter_low.contains("repeater")
        || filter_low.contains("gatling")
        || filter_low.contains("distortion")
    {
        return cc == "weapongun";
    }
    false
}

fn is_compatible_for_slot(comp: &ShipComponent, slot: &ShipHardpointSlot) -> bool {
    if !category_matches(&comp.category, &slot.category.to_lowercase()) {
        return false;
    }
    if slot.exact_size_only || !matches!(slot.category.as_str(), "WeaponGun" | "Missile" | "MissileLauncher") {
        comp.size == slot.max_size
    } else {
        comp.size >= slot.min_size && comp.size <= slot.max_size
    }
}

pub fn component_sold_at_planet(comp: &ShipComponent, planet_norm: &str) -> bool {
    if planet_norm.is_empty() {
        return true;
    }
    comp.shops.iter().any(|s| s.planet.eq_ignore_ascii_case(planet_norm))
}

pub fn component_upgrade_score(comp: &ShipComponent) -> f64 {
    match comp.category.as_str() {
        "WeaponGun" => (comp.size as f64 * 100.0) + comp.stats.burst_dps * 0.7 + comp.stats.sustained_dps * 0.3,
        "Shield" => comp.stats.shield_hp + comp.stats.shield_regen * 2.5,
        "QuantumDrive" => comp.stats.qt_speed_mms * 2.0 + (15.0 - comp.stats.qt_spool_s).max(0.0) * 15.0 - (comp.stats.travel_10gm_s * 0.4),
        "PowerPlant" => comp.stats.power_gen as f64 * 100.0 + grade_bonus(&comp.grade) as f64,
        "Cooler" => comp.stats.cooling_gen as f64 * 100.0 + grade_bonus(&comp.grade) as f64,
        "Missile" => comp.stats.missile_damage + (comp.size as f64 * 500.0),
        "WeaponMining" => comp.stats.mining_power + comp.stats.mining_range_m * 2.0,
        _ => 0.0,
    }
}

fn build_upgrade_note(
    slot: &ShipHardpointSlot,
    best: Option<&ShipComponent>,
    local: Option<&ShipComponent>,
    planet: &str,
) -> String {
    let Some(b) = best else {
        return "Near peak meta for slot".to_string();
    };
    let eq_val = match slot.category.as_str() {
        "WeaponGun" => slot.equipped_item.as_ref().map(|c| c.stats.burst_dps).unwrap_or(0.0),
        "Shield" => slot.equipped_item.as_ref().map(|c| c.stats.shield_hp).unwrap_or(0.0),
        "QuantumDrive" => slot.equipped_item.as_ref().map(|c| c.stats.qt_speed_mms).unwrap_or(0.0),
        "PowerPlant" => slot.equipped_item.as_ref().map(|c| c.stats.power_gen as f64).unwrap_or(0.0),
        "Cooler" => slot.equipped_item.as_ref().map(|c| c.stats.cooling_gen as f64).unwrap_or(0.0),
        _ => 0.0,
    };
    let delta = match slot.category.as_str() {
        "WeaponGun" => format!("+{:.0} DPS/gun -> {}", (b.stats.burst_dps - eq_val).max(0.0), b.name),
        "Shield" => format!("+{:.0} HP -> {}", (b.stats.shield_hp - eq_val).max(0.0), b.name),
        "QuantumDrive" => format!("{:.0} Mm/s -> {}", b.stats.qt_speed_mms, b.name),
        "PowerPlant" => format!("Grade {} -> {}", b.grade, b.name),
        "Cooler" => format!("Grade {} -> {}", b.grade, b.name),
        _ => b.name.clone(),
    };
    if let Some(l) = local {
        if !planet.is_empty() && l.name != b.name {
            return format!("{delta} (Or {} @ {planet})", l.name);
        } else if !planet.is_empty() {
            return format!("{delta} (Sold @ {planet})");
        }
    }
    delta
}

fn compute_totals(
    slots: &[ShipHardpointSlot],
    mode: u8,
    qt_fuel_cap: f64,
    qt_base_range_m: f64,
    base_em: f64,
    base_ir: f64,
) -> ShipAggregateStats {
    let mut out = ShipAggregateStats::default();
    let mut gun_speeds: Vec<i64> = Vec::new();
    let mut em_extra = 0.0;
    let mut ir_extra = 0.0;
    let mut qt_fuel_scu_gm = 0.0;

    for s in slots {
        let item = match mode {
            0 => s.stock_item.as_ref(),
            1 => s.installed_item.as_ref().or(s.stock_item.as_ref()),
            _ => s.equipped_item.as_ref(),
        };
        let Some(c) = item else { continue };
        let cnt = s.count as f64;
        out.power_draw_est += c.stats.power_draw * cnt;
        em_extra += c.stats.em_sig * cnt;
        ir_extra += c.stats.ir_sig * cnt;

        match s.category.as_str() {
            "WeaponGun" => {
                out.total_burst_dps += c.stats.burst_dps * cnt;
                let sust = if c.stats.sustained_dps > 0.0 {
                    c.stats.sustained_dps
                } else {
                    c.stats.burst_dps * 0.65
                };
                out.total_sustained_dps += sust * cnt;
                out.total_alpha_damage += c.stats.alpha_damage * cnt;
                if c.stats.projectile_speed > 50.0 {
                    let spd = c.stats.projectile_speed.round() as i64;
                    if !gun_speeds.contains(&spd) {
                        gun_speeds.push(spd);
                    }
                }
            }
            "Missile" | "MissileLauncher" => {
                out.missile_damage_total += c.stats.missile_damage * cnt;
            }
            "Shield" => {
                out.shield_hp += c.stats.shield_hp * cnt;
                out.shield_regen += c.stats.shield_regen * cnt;
            }
            "QuantumDrive" => {
                out.qt_speed_mms = out.qt_speed_mms.max(c.stats.qt_speed_mms);
                if c.stats.travel_10gm_s > 0.0 {
                    out.qt_10gm_s = c.stats.travel_10gm_s;
                }
                if c.stats.qt_fuel_scu_gm > 0.0 {
                    qt_fuel_scu_gm = c.stats.qt_fuel_scu_gm;
                }
            }
            "PowerPlant" => out.power_gen += c.stats.power_gen * s.count as i64,
            "Cooler" => out.cooling_gen += c.stats.cooling_gen * s.count as i64,
            _ => {}
        }
    }

    out.em_signature = base_em + em_extra;
    out.ir_signature = base_ir + ir_extra;
    out.qt_max_range_gm = if qt_fuel_scu_gm > 0.0 && qt_fuel_cap > 0.0 {
        let raw_gm = qt_fuel_cap / qt_fuel_scu_gm;
        if raw_gm > 1500.0 && qt_base_range_m > 0.0 {
            (qt_base_range_m / 1_000_000_000.0).min(1500.0)
        } else {
            raw_gm.min(1500.0)
        }
    } else if qt_base_range_m > 0.0 {
        (qt_base_range_m / 1_000_000_000.0).min(1500.0)
    } else {
        0.0
    };

    gun_speeds.sort();
    out.pip_speeds = gun_speeds.clone();
    if let (Some(&min_v), Some(&max_v)) = (gun_speeds.first(), gun_speeds.last()) {
        if max_v - min_v > 150 {
            out.pip_mismatch_warning = Some(format!("Split PIPs: {min_v} vs {max_v} m/s"));
        }
    }
    out
}

fn format_alternatives_sentence(ship_name: &str, slot: &ShipHardpointSlot, alts: &[ShipComponent]) -> String {
    if alts.is_empty() {
        return String::new();
    }
    let fmt = crate::integrations::uex::format_auec_commas;
    let list: Vec<String> = alts
        .iter()
        .map(|c| {
            let metric = match c.category.as_str() {
                "Shield" => format!("{} HP", fmt(c.stats.shield_hp.round() as i64)),
                "QuantumDrive" => format!("{} Mm/s", fmt(c.stats.qt_speed_mms.round() as i64)),
                "WeaponGun" => format!("{} Burst DPS", fmt(c.stats.burst_dps.round() as i64)),
                "PowerPlant" => format!("Gen {}", c.stats.power_gen),
                "Cooler" => format!("Cool {}", c.stats.cooling_gen),
                _ => format!("Grade {}", c.grade),
            };
            let shop_txt = c
                .shops
                .first()
                .map(|s| format!("{} aUEC @ {}", fmt(s.price_auec), s.planet))
                .unwrap_or_else(|| format!("{} aUEC", fmt(c.lowest_price_auec)));
            format!("{} (S{}, {}, {})", c.name, c.size, metric, shop_txt)
        })
        .collect();
    format!(
        " Valid S{} {} upgrades that fit your {ship_name}: {}.",
        slot.max_size,
        slot.category,
        list.join("; ")
    )
}

pub fn squeeze_repeats(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev: Option<char> = None;
    for ch in s.chars() {
        if prev != Some(ch) {
            out.push(ch);
            prev = Some(ch);
        }
    }
    out
}

pub fn levenshtein(a: &str, b: &str) -> usize {
    let va: Vec<char> = a.chars().collect();
    let vb: Vec<char> = b.chars().collect();
    if va.is_empty() {
        return vb.len();
    }
    if vb.is_empty() {
        return va.len();
    }
    let mut prev: Vec<usize> = (0..=vb.len()).collect();
    let mut cur = vec![0usize; vb.len() + 1];
    for (i, ca) in va.iter().enumerate() {
        cur[0] = i + 1;
        for (j, cb) in vb.iter().enumerate() {
            let cost = usize::from(ca != cb);
            cur[j + 1] = (prev[j + 1] + 1).min(cur[j] + 1).min(prev[j] + cost);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[vb.len()]
}

pub fn fuzzy_token_distance(q: &str, cand: &str) -> Option<usize> {
    if q == cand {
        return Some(0);
    }
    let ql = q.chars().count();
    let cl = cand.chars().count();
    if ql <= 3 || cl <= 3 {
        return None;
    }
    let sq = squeeze_repeats(q);
    let sc = squeeze_repeats(cand);
    if sq == sc {
        return Some(1);
    }
    if ql >= 5 && cand.starts_with(q) {
        return Some(1);
    }
    let min_l = ql.min(cl);
    let d = levenshtein(q, cand);
    if min_l >= 6 && d <= 2 {
        return Some(2 + d);
    }
    if min_l >= 4 && d <= 1 {
        return Some(2 + d);
    }
    let min_sq = sq.chars().count().min(sc.chars().count());
    if min_sq >= 5 && levenshtein(&sq, &sc) <= 1 {
        return Some(3);
    }
    None
}

fn score_ship_match(query_tokens: &[&str], cand_name: &str, cand_slug: &str) -> Option<usize> {
    if query_tokens.is_empty() {
        return None;
    }
    let name_low = cand_name.to_lowercase();
    let slug_low = cand_slug.to_lowercase();
    let cand_tokens: Vec<&str> = name_low
        .split(|c: char| !c.is_alphanumeric())
        .chain(slug_low.split(|c: char| !c.is_alphanumeric()))
        .filter(|t| t.len() >= 2)
        .collect();
    if cand_tokens.is_empty() {
        return None;
    }
    let mut dist_sum = 0usize;
    let mut has_long = false;
    for &qt in query_tokens {
        if qt.chars().count() >= 4 {
            has_long = true;
        }
        let best_t = cand_tokens
            .iter()
            .filter_map(|&ct| fuzzy_token_distance(qt, ct))
            .min()?;
        dist_sum += best_t;
    }
    if !has_long && dist_sum > 0 {
        return None;
    }
    let name_tok_cnt = name_low
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| t.len() >= 2)
        .count();
    let extra_pen = name_tok_cnt.saturating_sub(query_tokens.len()) * 25;
    Some(dist_sum * 100 + extra_pen + cand_name.len())
}

fn find_best_ship_in_map(map: &HashMap<String, ShipSpec>, q_low: &str) -> Option<ShipSpec> {
    if q_low.is_empty() {
        return None;
    }
    if let Some(exact) = map
        .values()
        .filter(|s| {
            s.slug.to_lowercase() == q_low
                || s.name.to_lowercase() == q_low
                || s.class_name.to_lowercase() == q_low
        })
        .min_by_key(|s| usize::from(s.source == "curated_offline"))
    {
        return Some(exact.clone());
    }
    let tokens: Vec<&str> = q_low.split(|c: char| !c.is_alphanumeric()).filter(|t| t.len() >= 2).collect();
    if let Some(sub) = map
        .values()
        .filter(|s| {
            let nl = s.name.to_lowercase();
            let sl = s.slug.to_lowercase();
            tokens.iter().all(|t| nl.contains(t) || sl.contains(t)) || nl.contains(q_low)
        })
        .min_by_key(|s| (usize::from(s.source == "curated_offline"), s.name.len()))
        .cloned()
    {
        return Some(sub);
    }
    map.values()
        .filter_map(|s| score_ship_match(&tokens, &s.name, &s.slug).map(|sc| ((sc, usize::from(s.source == "curated_offline")), s)))
        .min_by_key(|(k, _)| *k)
        .map(|(_, s)| s.clone())
}

fn find_component_by_name(catalog: &[ShipComponent], name: &str, cat: Option<&str>) -> Option<ShipComponent> {
    let low = name.trim().to_lowercase();
    catalog
        .iter()
        .filter(|c| cat.map(|cc| category_matches(&c.category, &cc.to_lowercase())).unwrap_or(true))
        .find(|c| c.name.to_lowercase() == low || c.name.to_lowercase().contains(&low))
        .cloned()
}

// =========================================================================
// Curated Star Citizen 4.x Seed Catalog (Instant Offline + Guaranteed Fallback)
// =========================================================================

fn shop(planet: &str, terminal_name: &str, location_name: &str, price: i64) -> ShopListing {
    ShopListing {
        terminal_id: 0,
        terminal_name: terminal_name.to_string(),
        location_name: location_name.to_string(),
        planet: planet.to_string(),
        system: if planet == "Pyro" { "Pyro".into() } else { "Stanton".into() },
        price_auec: price,
    }
}

#[allow(clippy::too_many_arguments)]
fn gun(
    uuid: &str,
    name: &str,
    sub_type: &str,
    size: i64,
    mfg: &str,
    burst: f64,
    sustained: f64,
    alpha: f64,
    rpm: f64,
    spd: f64,
    range_m: f64,
    cap: i64,
    shops: Vec<ShopListing>,
) -> ShipComponent {
    let lowest = shops.iter().map(|s| s.price_auec).min().unwrap_or(0);
    ShipComponent {
        uuid: uuid.to_string(),
        slug: name.to_lowercase().replace([' ', '\''], "-"),
        name: name.to_string(),
        category: "WeaponGun".to_string(),
        sub_type: sub_type.to_string(),
        size,
        grade: "A".to_string(),
        class_name: "Military".to_string(),
        manufacturer: mfg.to_string(),
        stats: ComponentStats {
            burst_dps: burst,
            sustained_dps: sustained,
            alpha_damage: alpha,
            rpm,
            projectile_speed: spd,
            range_m,
            ammo_capacity: cap,
            ..Default::default()
        },
        shops,
        lowest_price_auec: lowest,
    }
}

fn shield_comp(uuid: &str, name: &str, grade: &str, cls: &str, size: i64, mfg: &str, hp: f64, regen: f64, delay: f64, shops: Vec<ShopListing>) -> ShipComponent {
    let lowest = shops.iter().map(|s| s.price_auec).min().unwrap_or(0);
    ShipComponent {
        uuid: uuid.into(),
        slug: name.to_lowercase().replace([' ', '\''], "-"),
        name: name.into(),
        category: "Shield".into(),
        sub_type: format!("{cls} Grade {grade}"),
        size,
        grade: grade.into(),
        class_name: cls.into(),
        manufacturer: mfg.into(),
        stats: ComponentStats { shield_hp: hp, shield_regen: regen, downed_delay_s: delay, ..Default::default() },
        shops,
        lowest_price_auec: lowest,
    }
}

fn qt_comp(uuid: &str, name: &str, grade: &str, cls: &str, size: i64, mfg: &str, spd_mms: f64, spool: f64, fuel: f64, t10: f64, shops: Vec<ShopListing>) -> ShipComponent {
    let lowest = shops.iter().map(|s| s.price_auec).min().unwrap_or(0);
    ShipComponent {
        uuid: uuid.into(),
        slug: name.to_lowercase().replace([' ', '\''], "-"),
        name: name.into(),
        category: "QuantumDrive".into(),
        sub_type: format!("{cls} Grade {grade}"),
        size,
        grade: grade.into(),
        class_name: cls.into(),
        manufacturer: mfg.into(),
        stats: ComponentStats {
            qt_speed_mms: spd_mms,
            qt_spool_s: spool,
            qt_fuel_scu_gm: fuel,
            travel_10gm_s: t10,
            ..Default::default()
        },
        shops,
        lowest_price_auec: lowest,
    }
}

fn power_comp(uuid: &str, name: &str, grade: &str, cls: &str, size: i64, mfg: &str, gen: i64, shops: Vec<ShopListing>) -> ShipComponent {
    let lowest = shops.iter().map(|s| s.price_auec).min().unwrap_or(0);
    ShipComponent {
        uuid: uuid.into(),
        slug: name.to_lowercase().replace([' ', '\''], "-"),
        name: name.into(),
        category: "PowerPlant".into(),
        sub_type: format!("{cls} Grade {grade}"),
        size,
        grade: grade.into(),
        class_name: cls.into(),
        manufacturer: mfg.into(),
        stats: ComponentStats { power_gen: gen, ..Default::default() },
        shops,
        lowest_price_auec: lowest,
    }
}

fn cooler_comp(uuid: &str, name: &str, grade: &str, cls: &str, size: i64, mfg: &str, cool: i64, shops: Vec<ShopListing>) -> ShipComponent {
    let lowest = shops.iter().map(|s| s.price_auec).min().unwrap_or(0);
    ShipComponent {
        uuid: uuid.into(),
        slug: name.to_lowercase().replace([' ', '\''], "-"),
        name: name.into(),
        category: "Cooler".into(),
        sub_type: format!("{cls} Grade {grade}"),
        size,
        grade: grade.into(),
        class_name: cls.into(),
        manufacturer: mfg.into(),
        stats: ComponentStats { cooling_gen: cool, ..Default::default() },
        shops,
        lowest_price_auec: lowest,
    }
}

pub fn seed_curated_components() -> Vec<ShipComponent> {
    let cm_a18 = |p| shop("ArcCorp", "CenterMass - Area 18", "Area18", p);
    let cm_nb = |p| shop("MicroTech", "CenterMass - New Babbage", "New Babbage", p);
    let cc_ori = |p| shop("Crusader", "Cousin Crows - Orison", "Orison", p);
    let dd_gh = |p| shop("Crusader", "Dumpers Depot - Grim HEX", "Grim HEX", p);
    let hd_lor = |p| shop("Hurston", "Hurston Dynamics Showcase - Lorville", "Lorville", p);
    let sw_hur = |p| shop("Hurston", "Ship Weapons - HUR-L3", "HUR-L3 Thundering Express", p);
    let sw_cru = |p| shop("Crusader", "Ship Weapons - CRU-L1", "CRU-L1 Ambitious Dream", p);
    let pb_ev = |p| shop("Hurston", "Platinum Bay - Everus Harbor", "Everus Harbor", p);
    let op_nb = |p| shop("MicroTech", "Omega Pro - New Babbage", "New Babbage", p);
    let chk_p = |p| shop("Pyro", "Checkmate Armory - Pyro II", "Checkmate Station", p);

    vec![
        // S1-S5 Laser Cannons
        gun("seed-m3a", "M3A Laser Cannon", "Laser Cannon", 1, "Behring", 205.0, 150.0, 74.0, 165.0, 1150.0, 1900.0, 0, vec![hd_lor(7900), cm_a18(7900), pb_ev(7800)]),
        gun("seed-omnisky-vi", "Omnisky VI Cannon", "Laser Cannon", 2, "Amon & Reese", 315.0, 220.0, 105.0, 180.0, 1400.0, 2100.0, 0, vec![cm_a18(14200), cc_ori(14600), cm_nb(14200)]),
        gun("seed-omnisky-ix", "Omnisky IX Cannon", "Laser Cannon", 3, "Amon & Reese", 460.0, 325.0, 155.0, 178.0, 1400.0, 2350.0, 0, vec![cm_a18(24500), cc_ori(25100), sw_cru(24100), cm_nb(24500)]),
        gun("seed-omnisky-xii", "Omnisky XII Cannon", "Laser Cannon", 4, "Amon & Reese", 680.0, 480.0, 230.0, 175.0, 1400.0, 2600.0, 0, vec![cm_a18(38900), cc_ori(39500), hd_lor(38900), cm_nb(38900)]),
        gun("seed-omnisky-xv", "Omnisky XV Cannon", "Laser Cannon", 5, "Amon & Reese", 1120.0, 810.0, 440.0, 152.0, 1250.0, 3100.0, 0, vec![cm_a18(68200), cc_ori(69400), cm_nb(68200)]),
        gun("seed-m4a", "M4A Laser Cannon", "Laser Cannon", 2, "Behring", 298.0, 215.0, 112.0, 160.0, 1150.0, 2100.0, 0, vec![hd_lor(12900), sw_cru(12500), dd_gh(13200)]),
        gun("seed-m5a", "M5A Laser Cannon", "Laser Cannon", 3, "Behring", 475.0, 340.0, 190.0, 150.0, 1150.0, 2400.0, 0, vec![hd_lor(23800), cc_ori(24200), dd_gh(24500), chk_p(26000)]),
        gun("seed-m6a", "M6A Laser Cannon", "Laser Cannon", 4, "Behring", 710.0, 505.0, 295.0, 144.0, 1150.0, 2650.0, 0, vec![hd_lor(37400), cm_a18(37400), sw_hur(36200)]),
        gun("seed-m7a", "M7A Laser Cannon", "Laser Cannon", 5, "Behring", 1210.0, 880.0, 560.0, 130.0, 1080.0, 3250.0, 0, vec![hd_lor(66800), cm_a18(66800)]),

        // S1-S5 Laser Repeaters & Distortion Repeaters
        gun("seed-cf-117", "CF-117 Bulldog Repeater", "Laser Repeater", 1, "Klaus & Werner", 228.0, 168.0, 18.0, 750.0, 1800.0, 1750.0, 0, vec![cm_a18(8600), cc_ori(8800), pb_ev(8500)]),
        gun("seed-cf-227", "CF-227 Badger Repeater", "Laser Repeater", 2, "Klaus & Werner", 340.0, 245.0, 27.0, 750.0, 1800.0, 1980.0, 0, vec![cm_a18(15200), cc_ori(15400), hd_lor(15200), dd_gh(15900)]),
        gun("seed-cf-337", "CF-337 Panther Repeater", "Laser Repeater", 3, "Klaus & Werner", 485.0, 345.0, 39.0, 750.0, 1800.0, 2250.0, 0, vec![cc_ori(25900), cm_a18(25500), hd_lor(25500), cm_nb(25500)]),
        gun("seed-cf-447", "CF-447 Rhino Repeater", "Laser Repeater", 4, "Klaus & Werner", 695.0, 495.0, 62.0, 675.0, 1800.0, 2500.0, 0, vec![cc_ori(41200), hd_lor(40500), cm_nb(40500)]),
        gun("seed-cf-557", "CF-557 Galdereen Repeater", "Laser Repeater", 5, "Klaus & Werner", 1090.0, 770.0, 125.0, 520.0, 1650.0, 2900.0, 0, vec![cc_ori(71500), cm_nb(70900)]),
        gun("seed-attrition-3", "Attrition-3 Repeater", "Laser Repeater", 3, "Hurston Dynamics", 590.0, 395.0, 48.0, 740.0, 1250.0, 2100.0, 0, vec![hd_lor(29400), sw_hur(28100)]),
        gun("seed-attrition-4", "Attrition-4 Repeater", "Laser Repeater", 4, "Hurston Dynamics", 865.0, 580.0, 82.0, 630.0, 1250.0, 2380.0, 0, vec![hd_lor(46800), sw_hur(44900)]),
        gun("seed-attrition-5", "Attrition-5 Repeater", "Laser Repeater", 5, "Hurston Dynamics", 1420.0, 960.0, 195.0, 435.0, 1180.0, 2850.0, 0, vec![hd_lor(79200)]),

        // S2-S5 Ballistic Cannons
        gun("seed-tarantula-2", "Tarantula GT-870 Mk2", "Ballistic Cannon", 2, "Gallenson Tactical", 360.0, 280.0, 130.0, 165.0, 1220.0, 2300.0, 180, vec![cc_ori(13900), dd_gh(14100), sw_cru(13200)]),
        gun("seed-tarantula-3", "Tarantula GT-870 Mk3", "Ballistic Cannon", 3, "Gallenson Tactical", 535.0, 420.0, 200.0, 160.0, 1220.0, 2550.0, 160, vec![cc_ori(23800), dd_gh(24100), sw_cru(22900), cm_a18(23800)]),
        gun("seed-broadsword", "11-Series Broadsword Cannon", "Ballistic Cannon", 3, "Behring", 560.0, 440.0, 185.0, 182.0, 1180.0, 2620.0, 190, vec![cm_a18(25200), cm_nb(25200), sw_hur(24100)]),
        gun("seed-deadbolt-iii", "Deadbolt III Cannon", "Ballistic Cannon", 3, "Behring", 595.0, 470.0, 320.0, 112.0, 1060.0, 2700.0, 125, vec![dd_gh(26900), hd_lor(26400), chk_p(27500)]),
        gun("seed-deadbolt-iv", "Deadbolt IV Cannon", "Ballistic Cannon", 4, "Behring", 890.0, 710.0, 480.0, 110.0, 1060.0, 2950.0, 120, vec![dd_gh(43200), cc_ori(42600), hd_lor(42200), chk_p(44800)]),
        gun("seed-deadbolt-v", "Deadbolt V Cannon", "Ballistic Cannon", 5, "Behring", 1540.0, 1240.0, 880.0, 105.0, 1020.0, 3350.0, 110, vec![dd_gh(76500), hd_lor(75200), chk_p(78000)]),

        // S3-S5 Ballistic Gatlings
        gun("seed-mantis", "Mantis GT-220 Gatling", "Ballistic Gatling", 3, "Gallenson Tactical", 575.0, 460.0, 24.0, 1440.0, 1380.0, 2000.0, 950, vec![dd_gh(23400), cc_ori(23800), cm_a18(23400)]),
        gun("seed-ad4b", "AD4B Ballistic Gatling", "Ballistic Gatling", 4, "Behring", 980.0, 790.0, 42.0, 1400.0, 1150.0, 2450.0, 1400, vec![cc_ori(45800), cm_a18(45400), dd_gh(46200)]),
        gun("seed-ad5b", "AD5B Ballistic Gatling", "Ballistic Gatling", 5, "Behring", 1680.0, 1390.0, 72.0, 1400.0, 1150.0, 2900.0, 2600, vec![cc_ori(82500), cm_a18(81900)]),
        gun("seed-xj2", "XJ2 Distortion Repeater", "Distortion Repeater", 2, "Joker Engineering", 210.0, 155.0, 22.0, 580.0, 1400.0, 1850.0, 0, vec![dd_gh(13800), op_nb(13500)]),
        gun("seed-xj3", "XJ3 Distortion Repeater", "Distortion Repeater", 3, "Joker Engineering", 315.0, 235.0, 34.0, 560.0, 1400.0, 2100.0, 0, vec![dd_gh(22900), cm_a18(22400)]),
        gun("seed-xj4", "XJ4 Distortion Cannon", "Distortion Cannon", 4, "Joker Engineering", 490.0, 360.0, 185.0, 160.0, 1180.0, 2400.0, 0, vec![dd_gh(36400), cc_ori(35900)]),

        // Shields (S1-S3)
        shield_comp("seed-fr66", "FR-66", "A", "Military", 1, "Gorgon Defender", 2150.0, 290.0, 5.2, vec![cc_ori(24500), cm_nb(24200), pb_ev(24200)]),
        shield_comp("seed-palisade", "Palisade", "A", "Industrial", 1, "Basilisk", 2320.0, 210.0, 6.4, vec![dd_gh(22800), cm_a18(22500)]),
        shield_comp("seed-chimalli", "5MA 'Chimalli'", "B", "Civilian", 2, "Shubin Interstellar", 14400.0, 920.0, 6.8, vec![cc_ori(54000), pb_ev(53500)]),
        shield_comp("seed-fr76", "FR-76", "A", "Military", 2, "Gorgon Defender", 17200.0, 1320.0, 5.1, vec![cc_ori(78400), chk_p(81000)]),
        shield_comp("seed-rampart", "Rampart", "A", "Industrial", 2, "Basilisk", 18400.0, 980.0, 6.2, vec![op_nb(74200), hd_lor(74200)]),
        shield_comp("seed-fr86", "FR-86", "A", "Military", 3, "Gorgon Defender", 118000.0, 5200.0, 7.1, vec![cc_ori(142000), op_nb(141500)]),
        shield_comp("seed-parapet", "Parapet", "A", "Industrial", 3, "Basilisk", 132000.0, 3900.0, 8.8, vec![hd_lor(138000), cm_a18(138000)]),

        // Quantum Drives (S1-S3)
        qt_comp("seed-atlas", "Atlas", "A", "Civilian", 1, "Wei-Tek", 151.0, 5.0, 0.011, 212.0, vec![pb_ev(17900), op_nb(17900), cc_ori(18200)]),
        qt_comp("seed-vk00", "VK-00", "A", "Military", 1, "Tarsus", 283.0, 3.6, 0.024, 152.0, vec![cc_ori(28900), dd_gh(29500)]),
        qt_comp("seed-khaos", "Khaos", "C", "Civilian", 2, "Tarsus", 218.0, 6.1, 0.021, 146.0, vec![op_nb(46500), pb_ev(46500)]),
        qt_comp("seed-xl1", "XL-1", "A", "Military", 2, "Tarsus", 260.0, 4.1, 0.029, 128.0, vec![cc_ori(94500), dd_gh(96000), chk_p(99000)]),
        qt_comp("seed-hemera", "Hemera", "A", "Civilian", 2, "ArcCorp", 232.0, 4.8, 0.017, 139.0, vec![cm_a18(78200), pb_ev(78200)]),
        qt_comp("seed-ts2", "TS-2", "A", "Military", 3, "Tarsus", 595.0, 6.2, 0.042, 86.0, vec![cc_ori(184000), op_nb(182000)]),

        // Power Plants (S1-S3)
        power_comp("seed-regulus", "Regulus", "B", "Civilian", 1, "Aegis", 11, vec![pb_ev(16400), op_nb(16400)]),
        power_comp("seed-js300", "JS-300", "A", "Military", 1, "Aegis", 15, vec![cc_ori(24800), cm_a18(24500)]),
        power_comp("seed-fullforce", "FullForce", "B", "Civilian", 2, "RSI", 18, vec![pb_ev(41200), op_nb(41200)]),
        power_comp("seed-js400", "JS-400", "A", "Military", 2, "Aegis", 24, vec![cc_ori(69500), dd_gh(71200)]),
        power_comp("seed-durango", "Durango", "A", "Military", 3, "Juno", 36, vec![op_nb(128000), hd_lor(128000)]),

        // Coolers (S1-S3)
        cooler_comp("seed-bracer", "Bracer", "C", "Civilian", 1, "Juno", 14, vec![pb_ev(14200), cc_ori(14400)]),
        cooler_comp("seed-ultraflow", "Ultra-Flow", "A", "Industrial", 1, "Juno", 19, vec![op_nb(22400), cc_ori(22800)]),
        cooler_comp("seed-coldsnap", "ColdSnap", "B", "Civilian", 2, "Wen/Cassel", 28, vec![pb_ev(34800), op_nb(34800)]),
        cooler_comp("seed-avalanche", "Avalanche", "A", "Military", 2, "Wen/Cassel", 48, vec![cc_ori(58400), dd_gh(59800)]),
        cooler_comp("seed-chillmax", "Chill-Max", "A", "Industrial", 3, "Wen/Cassel", 74, vec![op_nb(96200), hd_lor(96200)]),

        // Iconic Missiles & Mining Lasers (Offline Seed)
        ShipComponent {
            uuid: "seed-taskforce1".into(),
            slug: "taskforce-i".into(),
            name: "Taskforce I Missile".into(),
            category: "Missile".into(),
            sub_type: "EM Missile S1".into(),
            size: 1,
            grade: "B".into(),
            class_name: "Missile".into(),
            manufacturer: "Behring".into(),
            stats: ComponentStats { missile_damage: 1125.0, missile_signal: "EM".into(), missile_lock_s: 0.7, projectile_speed: 620.0, range_m: 10000.0, ..Default::default() },
            shops: vec![cc_ori(650), cm_a18(640)],
            lowest_price_auec: 640,
        },
        ShipComponent {
            uuid: "seed-rattler2".into(),
            slug: "rattler-ii".into(),
            name: "Rattler II Cluster Missile".into(),
            category: "Missile".into(),
            sub_type: "IR Missile S2".into(),
            size: 2,
            grade: "B".into(),
            class_name: "Missile".into(),
            manufacturer: "Firestorm".into(),
            stats: ComponentStats { missile_damage: 1950.0, missile_signal: "IR".into(), missile_lock_s: 1.1, projectile_speed: 580.0, range_m: 12000.0, ..Default::default() },
            shops: vec![cc_ori(1450), hd_lor(1420)],
            lowest_price_auec: 1420,
        },
        ShipComponent {
            uuid: "seed-helix1".into(),
            slug: "helix-i-mining-laser".into(),
            name: "Helix I Mining Laser".into(),
            category: "WeaponMining".into(),
            sub_type: "Mining Laser".into(),
            size: 1,
            grade: "A".into(),
            class_name: "Mining".into(),
            manufacturer: "Greycat Industrial".into(),
            stats: ComponentStats { mining_power: 3150.0, mining_range_m: 60.0, mining_resistance_mod: -30.0, mining_instability_mod: 15.0, ..Default::default() },
            shops: vec![cc_ori(108000), cm_nb(108000)],
            lowest_price_auec: 108000,
        },
    ]
}

fn find_seed<'a>(list: &'a [ShipComponent], sub_name: &str) -> Option<ShipComponent> {
    list.iter().find(|c| c.name.contains(sub_name)).cloned()
}

pub fn seed_curated_ships(comps: &[ShipComponent]) -> HashMap<String, ShipSpec> {
    let mut map = HashMap::new();
    let specs: Vec<(&str, &str, &str, &str, &str, &str, [f32; 3], f64, f64, f64, f64, i64, Vec<(&str, &str, &str, usize, i64, &str)>)> = vec![
        ("rsi-zeus-es", "Zeus Mk II ES", "RSI_Zeus_ES", "Roberts Space Industries", "Exploration", "delta_wedge", [46.0, 36.5, 8.5], 32000.0, 205.0, 1025.0, 32.0, 3, vec![
            ("nose_guns", "Nose Weapons", "WeaponGun", 2, 4, "Omnisky XII"),
            ("turret_guns", "Remote Turret", "WeaponGun", 2, 3, "CF-337 Panther"),
            ("shields", "Shield Generators", "Shield", 4, 2, "Chimalli"),
            ("quantum_drive", "Quantum Drive", "QuantumDrive", 1, 2, "Khaos"),
            ("power_plants", "Power Plants", "PowerPlant", 2, 2, "FullForce"),
            ("coolers", "Coolers", "Cooler", 2, 2, "ColdSnap"),
        ]),
        ("rsi-zeus-cl", "Zeus Mk II CL", "RSI_Zeus_CL", "Roberts Space Industries", "Medium Freight", "delta_wedge", [46.0, 36.5, 8.5], 32000.0, 200.0, 1000.0, 128.0, 3, vec![
            ("nose_guns", "Nose Weapons", "WeaponGun", 2, 4, "Omnisky XII"),
            ("turret_guns", "Remote Turret", "WeaponGun", 2, 3, "CF-337 Panther"),
            ("shields", "Shield Generators", "Shield", 3, 2, "Chimalli"),
            ("quantum_drive", "Quantum Drive", "QuantumDrive", 1, 2, "Khaos"),
            ("power_plants", "Power Plants", "PowerPlant", 2, 2, "FullForce"),
            ("coolers", "Coolers", "Cooler", 2, 2, "ColdSnap"),
        ]),
        ("drak-cutlass-black", "Cutlass Black", "DRAK_Cutlass_Black", "Drake Interplanetary", "Multi-Role Medium", "twin_boom", [37.5, 26.5, 11.5], 30420.0, 212.0, 1110.0, 46.0, 3, vec![
            ("nose_guns", "Body Weapons", "WeaponGun", 2, 3, "Mantis GT-220"),
            ("wing_guns", "Wing Weapons", "WeaponGun", 2, 3, "CF-337 Panther"),
            ("turret_guns", "Manned Turret", "WeaponGun", 2, 3, "CF-337 Panther"),
            ("shields", "Shield Generators", "Shield", 1, 2, "Chimalli"),
            ("quantum_drive", "Quantum Drive", "QuantumDrive", 1, 2, "Khaos"),
            ("power_plants", "Power Plants", "PowerPlant", 1, 2, "FullForce"),
            ("coolers", "Coolers", "Cooler", 2, 2, "ColdSnap"),
        ]),
        ("aegs-gladius", "Gladius", "AEGS_Gladius", "Aegis Dynamics", "Light Fighter", "sleek_fighter", [21.0, 17.5, 5.5], 9150.0, 228.0, 1285.0, 0.0, 1, vec![
            ("nose_guns", "Nose Mount", "WeaponGun", 1, 3, "Mantis GT-220"),
            ("wing_guns", "Wing Mounts", "WeaponGun", 2, 3, "CF-337 Panther"),
            ("shields", "Shield Generators", "Shield", 2, 1, "FR-66"),
            ("quantum_drive", "Quantum Drive", "QuantumDrive", 1, 1, "Atlas"),
            ("power_plants", "Power Plant", "PowerPlant", 1, 1, "Regulus"),
            ("coolers", "Coolers", "Cooler", 2, 1, "Bracer"),
        ]),
        ("aegs-avenger-titan", "Avenger Titan", "AEGS_Avenger_Titan", "Aegis Dynamics", "Light Courier", "sleek_fighter", [22.5, 16.5, 5.5], 11200.0, 218.0, 1210.0, 8.0, 1, vec![
            ("nose_guns", "Nose Mount", "WeaponGun", 1, 4, "Mantis GT-220"),
            ("wing_guns", "Wing Mounts", "WeaponGun", 2, 3, "CF-337 Panther"),
            ("shields", "Shield Generators", "Shield", 2, 1, "FR-66"),
            ("quantum_drive", "Quantum Drive", "QuantumDrive", 1, 1, "Atlas"),
            ("power_plants", "Power Plant", "PowerPlant", 1, 1, "Regulus"),
            ("coolers", "Coolers", "Cooler", 2, 1, "Bracer"),
        ]),
        ("anvl-arrow", "Arrow", "ANVL_Arrow", "Anvil Aerospace", "Light Fighter", "sleek_fighter", [16.0, 12.0, 4.0], 8200.0, 232.0, 1300.0, 0.0, 1, vec![
            ("wing_guns", "Wing Mounts", "WeaponGun", 2, 3, "CF-337 Panther"),
            ("turret_guns", "Remote Turret", "WeaponGun", 2, 1, "CF-117 Bulldog"),
            ("shields", "Shield Generator", "Shield", 1, 1, "FR-66"),
            ("quantum_drive", "Quantum Drive", "QuantumDrive", 1, 1, "Atlas"),
            ("power_plants", "Power Plant", "PowerPlant", 1, 1, "Regulus"),
            ("coolers", "Coolers", "Cooler", 2, 1, "Bracer"),
        ]),
        ("rsi-aurora-mr", "Aurora MR", "RSI_Aurora_MR", "Roberts Space Industries", "Starter Pathfinder", "sleek_fighter", [18.5, 8.0, 4.0], 7800.0, 200.0, 1140.0, 3.0, 1, vec![
            ("pilot_guns", "Main Weapons", "WeaponGun", 4, 1, "M3A Laser"),
            ("shields", "Shield Generators", "Shield", 2, 1, "FR-66"),
            ("quantum_drive", "Quantum Drive", "QuantumDrive", 1, 1, "Atlas"),
            ("power_plants", "Power Plant", "PowerPlant", 1, 1, "Regulus"),
            ("coolers", "Coolers", "Cooler", 2, 1, "Bracer"),
        ]),
        ("rsi-constellation-andromeda-gs", "Constellation Mk IV Andromeda", "RSI_Constellation_Andromeda_GS", "Roberts Space Industries", "Medium Gunship", "heavy_corvette", [61.2, 26.2, 14.0], 112000.0, 175.0, 910.0, 96.0, 4, vec![
            ("pilot_guns", "Nacelle Weapons", "WeaponGun", 4, 5, "CF-557 Galdereen"),
            ("turret_guns", "Dorsal & Ventral Turrets", "WeaponGun", 4, 3, "CF-337 Panther"),
            ("shields", "Shield Generator", "Shield", 1, 3, "FR-86"),
            ("quantum_drive", "Quantum Drive", "QuantumDrive", 1, 3, "TS-2"),
            ("power_plants", "Power Plants", "PowerPlant", 1, 3, "Durango"),
            ("coolers", "Coolers", "Cooler", 2, 2, "ColdSnap"),
        ]),
        ("drak-corsair", "Corsair", "DRAK_Corsair", "Drake Interplanetary", "Exploration Gunship", "asym_corsair", [55.0, 58.0, 14.0], 92000.0, 180.0, 960.0, 72.0, 4, vec![
            ("nose_guns", "Chin Weapons", "WeaponGun", 2, 4, "M6A"),
            ("wing_guns", "Wing Batteries", "WeaponGun", 4, 5, "M7A"),
            ("turret_guns", "Remote & Side Turrets", "WeaponGun", 4, 2, "CF-227 Badger"),
            ("shields", "Shield Generator", "Shield", 1, 3, "FR-86"),
            ("quantum_drive", "Quantum Drive", "QuantumDrive", 1, 3, "TS-2"),
            ("power_plants", "Power Plant", "PowerPlant", 1, 3, "Durango"),
        ]),
        ("misc-prospector", "Prospector", "MISC_Prospector", "MISC", "Industrial Mining", "industrial_hauler", [24.0, 14.0, 7.0], 18500.0, 190.0, 980.0, 32.0, 1, vec![
            ("nose_guns", "Defensive Mounts", "WeaponGun", 2, 1, "M3A Laser"),
            ("shields", "Shield Generators", "Shield", 2, 1, "Palisade"),
            ("quantum_drive", "Quantum Drive", "QuantumDrive", 1, 1, "Atlas"),
            ("power_plants", "Power Plant", "PowerPlant", 1, 1, "Regulus"),
            ("coolers", "Coolers", "Cooler", 2, 1, "Bracer"),
        ]),
    ];

    let all_names: Vec<String> = specs.iter().map(|s| s.1.to_string()).collect();

    for (slug, name, class_name, mfg, role, arch, dims, hp, scm, nav, cargo, crew, raw_slots) in specs {
        let mut grouped = HashMap::new();
        let mut counts = HashMap::new();
        for (gid, lbl, cat, cnt, max_sz, item_hint) in raw_slots {
            counts.insert(gid.to_string(), cnt);
            let stock = find_seed(comps, item_hint);
            let exact = is_exact_size_category(cat);
            let min_sz = if exact { max_sz } else { 1 };
            grouped.insert(gid.to_string(), (lbl.to_string(), cat.to_string(), min_sz, max_sz, exact, stock));
        }
        let slot_groups = finalize_slot_groups(grouped, counts);
        let base_totals = compute_totals(&slot_groups, 0, 4.5, 420_000_000_000.0, 8200.0, 4400.0);
        let installed_totals = base_totals.clone();
        let current_totals = base_totals.clone();
        map.insert(
            slug.to_string(),
            ShipSpec {
                slug: slug.to_string(),
                name: name.to_string(),
                class_name: class_name.to_string(),
                manufacturer: mfg.to_string(),
                role: role.to_string(),
                chassis_archetype: arch.to_string(),
                dimensions: dims,
                hull_hp: hp,
                scm_mps: scm,
                nav_max_mps: nav,
                cargo_scu: cargo,
                crew_max: crew,
                pitch_deg_s: 34.0,
                yaw_deg_s: 32.0,
                roll_deg_s: 112.0,
                h2_fuel_capacity: 8.5,
                qt_fuel_capacity: 4.5,
                qt_base_range_m: 420_000_000_000.0,
                base_ir: 4400.0,
                base_em: 8200.0,
                source: "curated_offline".to_string(),
                slot_groups,
                base_totals,
                installed_totals,
                current_totals,
                modified_slots: 0,
                installed_slots: 0,
                planned_slots: 0,
                saved_hangar_ships: Vec::new(),
                owned_hangar_ships: Vec::new(),
                hangar_status: None,
                hardpoint_envelope: String::new(),
                parse_schema_ver: SHIP_PARSE_SCHEMA_VER,
                all_ships_catalog: Vec::new(),
                available_ships: all_names.clone(),
            },
        );
    }
    map
}
