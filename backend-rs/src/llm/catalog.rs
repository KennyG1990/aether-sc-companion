//! OpenRouter Full Model Catalog Retriever, Deterministic Capability Multi-Tagger & OAuth 2.0 PKCE Manager.

use crate::config::AetherConfig;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use once_cell::sync::Lazy;
use rand::RngCore;
use regex::Regex;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use url::Url;

pub const ALL_KNOWN_TAGS: &[&str] = &[
    "voice-copilot",
    "tool-calling",
    "ultra-fast",
    "fast",
    "deep-thinking",
    "reasoning",
    "coding",
    "roleplay-persona",
    "vision",
    "long-context",
    "free",
    "budget",
    "frontier",
];

static DEEP_THINK_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?:\br1\b|/o1\b|/o3\b|/o4\b|qwq|thinking|reasoner|opus)").unwrap());
static ULTRA_FAST_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?:flash|haiku|mini|nano|\b3b\b|\b7b\b|\b8b\b|\b9b\b|\b12b\b|\b14b\b|small|instant|lite|nitro|turbo)").unwrap()
});

fn now_epoch() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

fn safe_per_million(val: &Value) -> f64 {
    if let Some(f) = val.as_f64() {
        return (f * 1_000_000.0).max(0.0);
    }
    if let Some(s) = val.as_str() {
        if let Ok(f) = s.parse::<f64>() {
            return (f * 1_000_000.0).max(0.0);
        }
    }
    0.0
}

pub fn fallback_models_raw() -> Vec<Value> {
    vec![
        json!({"id":"google/gemini-2.5-flash","name":"Google: Gemini 2.5 Flash","context_length":1048576,"pricing":{"prompt":"0.00000015","completion":"0.00000060"},"supported_parameters":["tools","tool_choice"],"architecture":{"modality":"text+image->text","input_modalities":["text","image"]},"description":"Ultra-fast low-latency multimodal workhorse with strong tool calling."}),
        json!({"id":"anthropic/claude-3.7-sonnet","name":"Anthropic: Claude 3.7 Sonnet","context_length":200000,"pricing":{"prompt":"0.000003","completion":"0.000015"},"supported_parameters":["tools","tool_choice"],"architecture":{"modality":"text+image->text","input_modalities":["text","image"]},"description":"Flagship coding, reasoning, nuance, and character roleplay with elite tool calling."}),
        json!({"id":"anthropic/claude-3.5-haiku","name":"Anthropic: Claude 3.5 Haiku","context_length":200000,"pricing":{"prompt":"0.0000008","completion":"0.000004"},"supported_parameters":["tools","tool_choice"],"architecture":{"modality":"text+image->text","input_modalities":["text","image"]},"description":"Snappy, witty low-latency Anthropic model ideal for real-time voice companions."}),
        json!({"id":"openai/gpt-4o-mini","name":"OpenAI: GPT-4o-mini","context_length":128000,"pricing":{"prompt":"0.00000015","completion":"0.0000006"},"supported_parameters":["tools","tool_choice"],"architecture":{"modality":"text+image->text","input_modalities":["text","image"]},"description":"Fast, budget-friendly OpenAI model with reliable function calling."}),
        json!({"id":"openai/gpt-4o","name":"OpenAI: GPT-4o","context_length":128000,"pricing":{"prompt":"0.0000025","completion":"0.00001"},"supported_parameters":["tools","tool_choice"],"architecture":{"modality":"text+image->text","input_modalities":["text","image"]},"description":"Flagship multimodal OpenAI generalist with fast response times and tool use."}),
        json!({"id":"google/gemini-2.5-pro","name":"Google: Gemini 2.5 Pro","context_length":1048576,"pricing":{"prompt":"0.00000125","completion":"0.00001"},"supported_parameters":["tools","tool_choice","reasoning"],"architecture":{"modality":"text+image->text","input_modalities":["text","image"]},"description":"Frontier deep reasoning, coding, and 1M context analysis."}),
        json!({"id":"deepseek/deepseek-chat-v3-0324","name":"DeepSeek: DeepSeek V3","context_length":128000,"pricing":{"prompt":"0.00000027","completion":"0.0000011"},"supported_parameters":["tools","tool_choice"],"architecture":{"modality":"text->text","input_modalities":["text"]},"description":"High-intelligence, low-cost general, coding, and roleplay model."}),
        json!({"id":"deepseek/deepseek-r1","name":"DeepSeek: R1 (Reasoning)","context_length":128000,"pricing":{"prompt":"0.00000055","completion":"0.00000219"},"supported_parameters":["reasoning"],"architecture":{"modality":"text->text","input_modalities":["text"]},"description":"Slow deep chain-of-thought reasoning specialist."}),
        json!({"id":"meta-llama/llama-3.3-70b-instruct","name":"Meta: Llama 3.3 70B Instruct","context_length":131072,"pricing":{"prompt":"0.00000012","completion":"0.0000003"},"supported_parameters":["tools","tool_choice"],"architecture":{"modality":"text->text","input_modalities":["text"]},"description":"Fast open-weights 70B instruct model with tool support."}),
    ]
}

pub fn classify_openrouter_model(raw: &Value) -> Value {
    let mid = raw["id"].as_str().unwrap_or("").trim();
    let name = raw["name"].as_str().unwrap_or(mid).trim();
    let desc = raw["description"].as_str().unwrap_or("").trim();
    let ctx = raw["context_length"].as_u64().unwrap_or(0);
    let pricing = &raw["pricing"];
    let prompt_m = safe_per_million(&pricing["prompt"]);
    let comp_m = safe_per_million(&pricing["completion"]);
    let supp: HashSet<String> = raw["supported_parameters"]
        .as_array()
        .map(|a| a.iter().filter_map(Value::as_str).map(|s| s.to_lowercase()).collect())
        .unwrap_or_default();
    let modality = raw["architecture"]["modality"].as_str().unwrap_or("").to_lowercase();
    let in_mods: Vec<String> = raw["architecture"]["input_modalities"]
        .as_array()
        .map(|a| a.iter().filter_map(Value::as_str).map(|s| s.to_lowercase()).collect())
        .unwrap_or_default();

    let blob = format!("{mid} {name} {desc}").to_lowercase();
    let slug = mid.to_lowercase();
    let mut tags: Vec<String> = Vec::new();

    let supports_tools = (supp.contains("tools") || supp.contains("tool_choice"))
        || (supp.is_empty()
            && !slug.contains(":free")
            && ["gpt-4", "claude-3", "gemini-2", "gemini-1.5", "mistral", "qwen", "llama-3.3", "command-r"]
                .iter()
                .any(|k| slug.contains(k)));
    if supports_tools {
        tags.push("tool-calling".into());
    }

    let is_deep_thinker = (supp.contains("reasoning")
        && ["-r1", "/o1", "/o3", "/o4", "qwq", "thinking", "reasoner"]
            .iter()
            .any(|k| slug.contains(k)))
        || DEEP_THINK_RE.is_match(&slug);
    let is_ultra_fast = !is_deep_thinker && (ULTRA_FAST_RE.is_match(&slug) || (comp_m > 0.0 && comp_m <= 0.45));

    if is_deep_thinker {
        tags.push("deep-thinking".into());
    } else if is_ultra_fast {
        tags.push("ultra-fast".into());
    } else {
        tags.push("fast".into());
    }

    if supports_tools && !is_deep_thinker && (is_ultra_fast || comp_m <= 16.0) {
        tags.push("voice-copilot".into());
    }
    if is_deep_thinker
        || ["reasoning", "math", "logic", "sonnet", "gpt-4o", "gpt-4.1", "gpt-5", "gemini-2.5-pro", "deepseek"]
            .iter()
            .any(|k| blob.contains(k))
    {
        tags.push("reasoning".into());
    }
    if ["code", "coding", "coder", "codestral", "devstral", "sonnet", "gpt-4", "deepseek", "qwen"]
        .iter()
        .any(|k| blob.contains(k))
    {
        tags.push("coding".into());
    }
    if ["roleplay", "character", "creative", "story", "hermes", "mytho", "euryale", "lumimaid", "claude", "mistral", "command-r"]
        .iter()
        .any(|k| blob.contains(k))
    {
        tags.push("roleplay-persona".into());
    }
    if in_mods.iter().any(|x| x == "image")
        || modality.contains("image")
        || ["vision", "-vl", "pixtral", "gpt-4o", "claude-3", "gemini"]
            .iter()
            .any(|k| slug.contains(k))
    {
        tags.push("vision".into());
    }
    if ctx >= 128_000 {
        tags.push("long-context".into());
    }

    let is_free = slug.contains(":free") || (prompt_m == 0.0 && comp_m == 0.0 && !pricing.is_null());
    if is_free {
        tags.push("free".into());
    } else if comp_m <= 0.65 {
        tags.push("budget".into());
    }

    if ["claude-3.7-sonnet", "claude-sonnet-4", "claude-opus-4", "gpt-4o", "gpt-4.1", "gpt-5", "gemini-2.5-pro", "/o3", "grok-3", "deepseek-r1"]
        .iter()
        .any(|k| slug.contains(k))
        && !slug.contains("mini")
        && !slug.contains("nano")
    {
        tags.push("frontier".into());
    }

    let has = |t: &str| tags.iter().any(|x| x == t);
    let category = if has("voice-copilot") && has("ultra-fast") {
        "Real-Time Voice Co-Pilot (Ultra-Fast + Tools)"
    } else if has("voice-copilot") && has("frontier") {
        "Flagship Co-Pilot (Smart + Tools)"
    } else if has("deep-thinking") {
        "Deep Reasoning (Slow Chain-of-Thought)"
    } else if has("coding") && supports_tools {
        "Coding & Tool Specialist"
    } else if has("roleplay-persona") {
        "Roleplay & Character Dialogue"
    } else {
        "General Purpose LLM"
    };

    let price_str = if is_free {
        "FREE".to_string()
    } else {
        format!("${prompt_m:.2}/${comp_m:.2} per 1M")
    };
    let ctx_str = if ctx >= 1000 { format!("{}k ctx", ctx / 1000) } else { String::new() };
    let detail = [category.to_string(), price_str.clone(), ctx_str]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");

    json!({
        "id": mid,
        "name": name,
        "category": category,
        "tags": tags,
        "supports_tools": supports_tools,
        "context_length": ctx,
        "prompt_per_m": (prompt_m * 10000.0).round() / 10000.0,
        "completion_per_m": (comp_m * 10000.0).round() / 10000.0,
        "price_label": price_str,
        "detail": detail,
        "description": desc.chars().take(240).collect::<String>(),
    })
}

#[derive(Default)]
pub struct OpenRouterCatalogAndAuth {
    models_cache: Mutex<(f64, Vec<Value>)>,
    pending_pkce: Mutex<HashMap<String, (String, f64)>>,
}

impl OpenRouterCatalogAndAuth {
    pub async fn get_catalog(&self, http: &reqwest::Client, force_refresh: bool) -> Vec<Value> {
        let now = now_epoch();
        if !force_refresh {
            let g = self.models_cache.lock().unwrap_or_else(|e| e.into_inner());
            if !g.1.is_empty() && now - g.0 < 900.0 {
                return g.1.clone();
            }
        }

        let mut raw_list: Vec<Value> = Vec::new();
        if let Ok(r) = http
            .get("https://openrouter.ai/api/v1/models")
            .timeout(std::time::Duration::from_secs(8))
            .send()
            .await
        {
            if r.status().is_success() {
                if let Ok(v) = r.json::<Value>().await {
                    if let Some(arr) = v["data"].as_array() {
                        raw_list = arr.clone();
                    }
                }
            }
        }
        if raw_list.is_empty() {
            raw_list = fallback_models_raw();
        }

        let mut classified: Vec<Value> = raw_list
            .iter()
            .filter(|m| !m["id"].as_str().unwrap_or("").is_empty())
            .map(classify_openrouter_model)
            .collect();

        classified.sort_by_key(|m| {
            let tags: Vec<&str> = m["tags"]
                .as_array()
                .map(|a| a.iter().filter_map(Value::as_str).collect())
                .unwrap_or_default();
            let has = |t: &str| tags.contains(&t);
            let tools = m["supports_tools"].as_bool().unwrap_or(false);
            (
                if has("voice-copilot") { 0 } else { 1 },
                if has("frontier") || has("ultra-fast") { 0 } else { 1 },
                if tools { 0 } else { 1 },
                m["name"].as_str().unwrap_or("").to_lowercase(),
            )
        });

        *self.models_cache.lock().unwrap_or_else(|e| e.into_inner()) = (now, classified.clone());
        classified
    }

    pub async fn search_best_candidates(
        &self,
        http: &reqwest::Client,
        current_model: &str,
        query: &str,
        desired_tags: &[String],
        limit: usize,
    ) -> Vec<Value> {
        let catalog = self.get_catalog(http, false).await;
        let q_low = query.trim().to_lowercase();
        let mut req_tags: HashSet<String> = desired_tags
            .iter()
            .map(|t| t.trim().to_lowercase())
            .filter(|t| !t.is_empty())
            .collect();

        if ["faster", "fast", "quick", "speed", "low latency", "snappy", "instant", "flash", "haiku", "mini"]
            .iter()
            .any(|w| q_low.contains(w))
        {
            req_tags.insert("ultra-fast".into());
        }
        if ["smart", "smarter", "smartest", "best", "flagship", "frontier"].iter().any(|w| q_low.contains(w)) {
            req_tags.insert("frontier".into());
        }
        if ["think", "reasoning", "deep", "math", "logic"].iter().any(|w| q_low.contains(w)) {
            req_tags.insert("reasoning".into());
        }
        if ["cheap", "cheaper", "budget", "low cost", "inexpensive"].iter().any(|w| q_low.contains(w)) {
            req_tags.insert("budget".into());
        }
        if q_low.contains("free") {
            req_tags.insert("free".into());
        }
        if ["roleplay", "character", "creative", "funny", "banter"].iter().any(|w| q_low.contains(w)) {
            req_tags.insert("roleplay-persona".into());
        }
        if ["code", "coding", "programming"].iter().any(|w| q_low.contains(w)) {
            req_tags.insert("coding".into());
        }

        let stop = ["change", "switch", "use", "pick", "choose", "model", "openrouter", "to", "a", "an", "the", "something", "faster", "fast", "quick", "smart", "smarter", "cheap", "cheaper", "free", "better", "good", "at", "for", "on", "your", "my", "please"];
        let specific: Vec<&str> = q_low
            .split(|c: char| !c.is_alphanumeric() && c != '-' && c != '.')
            .filter(|t| t.len() >= 2 && !stop.contains(t))
            .collect();

        let cur_low = current_model.trim().to_lowercase();
        let mut scored: Vec<(f64, Value)> = catalog
            .into_iter()
            .map(|m| {
                let mid_low = m["id"].as_str().unwrap_or("").to_lowercase();
                let name_low = m["name"].as_str().unwrap_or("").to_lowercase();
                let desc_low = m["description"].as_str().unwrap_or("").to_lowercase();
                let m_tags: HashSet<String> = m["tags"]
                    .as_array()
                    .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
                    .unwrap_or_default();
                let tools = m["supports_tools"].as_bool().unwrap_or(false);
                let comp_m = m["completion_per_m"].as_f64().unwrap_or(0.0);

                let mut sc = 0.0;
                if !q_low.is_empty() && (q_low == mid_low || q_low == name_low) {
                    sc += 60.0;
                }
                for tok in &specific {
                    if mid_low.contains(tok) {
                        sc += 14.0;
                    } else if name_low.contains(tok) {
                        sc += 10.0;
                    } else if desc_low.contains(tok) {
                        sc += 3.0;
                    }
                }
                for rt in &req_tags {
                    if m_tags.contains(rt) {
                        sc += 12.0;
                    } else {
                        sc -= 4.0;
                    }
                }
                sc += if tools { 9.0 } else { -8.0 };
                if m_tags.contains("voice-copilot") {
                    sc += 4.5;
                }
                if ["google/gemini-2.5", "anthropic/claude-", "openai/gpt-4", "deepseek/", "meta-llama/llama-3.3", "x-ai/grok", "qwen/qwen"]
                    .iter()
                    .any(|v| mid_low.starts_with(v))
                {
                    sc += 4.0;
                }
                if req_tags.contains("ultra-fast") || req_tags.contains("budget") {
                    sc += (2.0 - comp_m).max(0.0);
                }
                if m_tags.contains("frontier") && !req_tags.contains("ultra-fast") && !req_tags.contains("free") {
                    sc += 2.5;
                }
                if mid_low == cur_low && specific.is_empty() {
                    sc -= 20.0;
                }
                (sc, m)
            })
            .collect();

        scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        scored.into_iter().take(limit).map(|x| x.1).collect()
    }

    pub fn build_oauth_start_url(&self, callback_base: &str) -> Value {
        let now = now_epoch();
        let mut state_bytes = [0u8; 16];
        let mut ver_bytes = [0u8; 48];
        rand::thread_rng().fill_bytes(&mut state_bytes);
        rand::thread_rng().fill_bytes(&mut ver_bytes);
        let state = URL_SAFE_NO_PAD.encode(state_bytes);
        let verifier = URL_SAFE_NO_PAD.encode(ver_bytes);
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));

        {
            let mut g = self.pending_pkce.lock().unwrap_or_else(|e| e.into_inner());
            g.retain(|_, (_, ts)| now - *ts < 900.0);
            while g.len() >= 64 {
                if let Some(oldest) = g
                    .iter()
                    .min_by(|a, b| a.1 .1.partial_cmp(&b.1 .1).unwrap_or(std::cmp::Ordering::Equal))
                    .map(|(k, _)| k.clone())
                {
                    g.remove(&oldest);
                } else {
                    break;
                }
            }
            g.insert(state.clone(), (verifier, now));
        }

        let mut cb = Url::parse(callback_base).unwrap_or_else(|_| Url::parse("http://127.0.0.1:8785/api/llm/openrouter/callback").unwrap());
        cb.query_pairs_mut().append_pair("state", &state);
        let cb_str = cb.to_string();

        let mut auth = Url::parse("https://openrouter.ai/auth").unwrap();
        auth.query_pairs_mut()
            .append_pair("callback_url", &cb_str)
            .append_pair("code_challenge", &challenge)
            .append_pair("code_challenge_method", "S256");
        json!({
            "ok": true,
            "auth_url": auth.to_string(),
            "callback_url": cb_str,
        })
    }

    pub async fn exchange_oauth_code(
        &self,
        http: &reqwest::Client,
        cfg_mtx: &Mutex<AetherConfig>,
        code: &str,
        state: &str,
    ) -> (bool, String) {
        let entry = self
            .pending_pkce
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(state);
        let Some((verifier, _)) = entry else {
            return (false, "Invalid or expired OpenRouter OAuth PKCE state. Click 'Sign in with OpenRouter' again.".into());
        };
        let resp = http
            .post("https://openrouter.ai/api/v1/auth/keys")
            .json(&json!({
                "code": code,
                "code_verifier": verifier,
                "code_challenge_method": "S256",
            }))
            .timeout(std::time::Duration::from_secs(12))
            .send()
            .await;
        match resp {
            Ok(r) if r.status().is_success() => {
                let body: Value = r.json().await.unwrap_or_else(|_| json!({}));
                let key = body["key"].as_str().unwrap_or("").trim().to_string();
                if key.is_empty() {
                    return (false, "OpenRouter OAuth response did not contain an API key.".into());
                }
                let mut c = cfg_mtx.lock().unwrap_or_else(|e| e.into_inner());
                c.openrouter_api_key = key;
                c.llm_provider = "openrouter".into();
                c.save_to_disk();
                (true, "OpenRouter connected via OAuth 2.0 PKCE and encrypted locally with Windows DPAPI!".into())
            }
            Ok(r) => (false, format!("OpenRouter PKCE exchange returned HTTP {}.", r.status().as_u16())),
            Err(e) => (false, format!("OpenRouter PKCE key exchange failed: {e}")),
        }
    }

    pub async fn probe_key_status(&self, http: &reqwest::Client, cfg: &AetherConfig) -> Value {
        if cfg.openrouter_api_key.trim().is_empty() {
            return json!({"connected": false, "note": "No OpenRouter API key configured."});
        }
        match http
            .get("https://openrouter.ai/api/v1/auth/key")
            .bearer_auth(cfg.openrouter_api_key.trim())
            .timeout(std::time::Duration::from_secs(6))
            .send()
            .await
        {
            Ok(r) if r.status().is_success() => {
                let body: Value = r.json().await.unwrap_or_else(|_| json!({}));
                let d = &body["data"];
                let usage = d["usage"].as_f64().unwrap_or(0.0);
                json!({
                    "connected": true,
                    "label": d["label"].as_str().unwrap_or("Active Key"),
                    "usage_usd": (usage * 10000.0).round() / 10000.0,
                    "limit_usd": d["limit"],
                    "is_free_tier": d["is_free_tier"].as_bool().unwrap_or(false),
                })
            }
            Ok(r) => json!({"connected": false, "note": format!("OpenRouter rejected key (HTTP {}).", r.status().as_u16())}),
            Err(e) => json!({"connected": false, "note": format!("OpenRouter unreachable: {e}")}),
        }
    }
}
