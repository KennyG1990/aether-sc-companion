//! ElevenLabs Voice Engine (Own ElevenLabs Account OR Player2 Proxy), Whisper STT & 60s Player2 Heartbeat.

use crate::config::AetherConfig;
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use rand::seq::SliceRandom;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

fn now_epoch() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HeartbeatState {
    pub count: u64,
    pub last_ok: bool,
    pub last_at: Option<f64>,
    pub client_version: Option<String>,
    pub mod_id: String,
    pub interval_sec: u64,
    pub last_error: Option<String>,
}

pub struct VoiceEngine {
    pub heartbeat: Mutex<HeartbeatState>,
    cached_p2_voices: Mutex<Vec<Value>>,
    cached_direct_voices: Mutex<Vec<Value>>,
    cached_win_voices: Mutex<Vec<Value>>,
    cached_probe: Mutex<Option<Value>>,
}

impl VoiceEngine {
    pub fn new(game_key: &str) -> Self {
        Self {
            heartbeat: Mutex::new(HeartbeatState {
                count: 0,
                last_ok: false,
                last_at: None,
                client_version: None,
                mod_id: game_key.to_string(),
                interval_sec: 60,
                last_error: None,
            }),
            cached_p2_voices: Mutex::new(Vec::new()),
            cached_direct_voices: Mutex::new(Vec::new()),
            cached_win_voices: Mutex::new(Vec::new()),
            cached_probe: Mutex::new(None),
        }
    }

    pub async fn send_player2_heartbeat(&self, http: &reqwest::Client, cfg: &AetherConfig) -> Value {
        let base = cfg.player2_base_url.trim_end_matches('/');
        let now = now_epoch();
        let res = http
            .get(format!("{base}/v1/health"))
            .header("player2-game-key", &cfg.player2_game_key)
            .timeout(std::time::Duration::from_secs(4))
            .send()
            .await;

        let parsed: Result<Option<String>, String> = match res {
            Ok(r) if r.status().is_success() => {
                let body: Value = r.json().await.unwrap_or_else(|_| json!({}));
                Ok(body["client_version"]
                    .as_str()
                    .filter(|s| !s.trim().is_empty())
                    .map(str::to_string)
                    .or_else(|| Some("local".to_string())))
            }
            Ok(r) => Err(format!("HTTP {}", r.status().as_u16())),
            Err(e) => Err(e.to_string()),
        };

        let mut hb = self.heartbeat.lock().unwrap_or_else(|e| e.into_inner());
        hb.mod_id = cfg.player2_game_key.clone();
        hb.last_at = Some(now);
        match parsed {
            Ok(ver) => {
                hb.count += 1;
                hb.last_ok = true;
                hb.client_version = ver;
                hb.last_error = None;
            }
            Err(err_msg) => {
                hb.last_ok = false;
                hb.last_error = Some(err_msg);
            }
        }
        serde_json::to_value(&*hb).unwrap_or_else(|_| json!({}))
    }

    pub fn heartbeat_json(&self) -> Value {
        let hb = self.heartbeat.lock().unwrap_or_else(|e| e.into_inner());
        serde_json::to_value(&*hb).unwrap_or_else(|_| json!({}))
    }

    pub fn player2_status_json(&self, cfg: &AetherConfig) -> Value {
        let hb_val = self.heartbeat_json();
        let cached = self.cached_probe.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let online = hb_val["last_ok"].as_bool().unwrap_or(false)
            || cached.as_ref().and_then(|c| c["api_online"].as_bool()).unwrap_or(false);
        let client_version = hb_val["client_version"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| {
                cached
                    .as_ref()
                    .and_then(|c| c["client_version"].as_str())
                    .filter(|s| !s.trim().is_empty())
            })
            .map(|s| json!(s))
            .unwrap_or_else(|| if online { json!("local") } else { Value::Null });
        let base = cfg.player2_base_url.trim_end_matches('/');
        json!({
            "api_online": online,
            "base_url": base,
            "mod_id": cfg.player2_game_key,
            "client_version": client_version,
            "heartbeat": hb_val,
            "joules": cached.as_ref().map(|c| c["joules"].clone()).unwrap_or(Value::Null),
            "patron_tier": cached.as_ref().map(|c| c["patron_tier"].clone()).unwrap_or(Value::Null),
            "elevenlabs_voices_count": cached.as_ref().and_then(|c| c["elevenlabs_voices_count"].as_u64()).unwrap_or(0),
            "mcp_online": cached.as_ref().and_then(|c| c["mcp_online"].as_bool()).unwrap_or(false),
            "mcp_server": cached.as_ref().map(|c| c["mcp_server"].clone()).unwrap_or(Value::Null),
        })
    }

    fn normalize_voices(raw: &[Value]) -> Vec<Value> {
        let mut seen = HashSet::new();
        let mut items = Vec::new();
        let mut name_counts: HashMap<String, usize> = HashMap::new();

        for v in raw {
            let vid = v["voice_id"].as_str().or_else(|| v["id"].as_str()).unwrap_or("").trim();
            if vid.is_empty() || !seen.insert(vid.to_string()) {
                continue;
            }
            let labels = &v["labels"];
            let name = v["name"].as_str().unwrap_or("Unknown").trim();
            let accent = labels["accent"].as_str().or_else(|| v["accent"].as_str()).unwrap_or("").to_lowercase();
            let gender = labels["gender"].as_str().or_else(|| v["gender"].as_str()).unwrap_or("").to_lowercase();
            let age = labels["age"].as_str().unwrap_or("").to_lowercase();
            let desc = labels["description"].as_str().or_else(|| v["description"].as_str()).unwrap_or("");
            let use_case = labels["use_case"].as_str().unwrap_or("");
            let category = v["category"].as_str().unwrap_or("").to_lowercase();
            let dup_key = format!("{name}|{accent}|{gender}").to_lowercase();
            *name_counts.entry(dup_key.clone()).or_insert(0) += 1;

            items.push(json!({
                "voice_id": vid,
                "name": name,
                "accent": accent,
                "gender": gender,
                "age": age,
                "description": desc,
                "use_case": use_case,
                "category": category,
                "_dup_key": dup_key,
            }));
        }

        for item in &mut items {
            let name = item["name"].as_str().unwrap_or("Voice");
            let accent = item["accent"].as_str().unwrap_or("");
            let gender = item["gender"].as_str().unwrap_or("");
            let cat = item["category"].as_str().unwrap_or("");
            let vid = item["voice_id"].as_str().unwrap_or("");
            let dk = item["_dup_key"].as_str().unwrap_or("").to_string();
            let tag = format!("{accent} {gender}").trim().to_string();
            let mut label = if tag.is_empty() {
                name.to_string()
            } else {
                format!("{name} ({tag})")
            };
            if cat == "cloned" || cat == "generated" {
                label = format!("★ {label} [{cat}]");
            }
            if name_counts.get(&dk).copied().unwrap_or(0) > 1 && vid.chars().count() >= 6 {
                let short_id: String = vid.chars().take(6).collect();
                label = format!("{label} · {short_id}");
            }
            if let Some(obj) = item.as_object_mut() {
                obj.insert("display_name".into(), json!(label));
                obj.remove("_dup_key");
            }
        }

        items.sort_by_key(|x| {
            let cat = x["category"].as_str().unwrap_or("");
            let acc = x["accent"].as_str().unwrap_or("");
            let gen = x["gender"].as_str().unwrap_or("");
            let name = x["name"].as_str().unwrap_or("").to_lowercase();
            (
                if cat == "cloned" || cat == "generated" { 0 } else { 1 },
                if acc == "british" && gen == "male" { 0 } else { 1 },
                if acc == "british" { 0 } else { 1 },
                name,
            )
        });
        items
    }

    fn apply_no_window_flags(cmd: &mut std::process::Command) {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        #[cfg(not(windows))]
        let _ = cmd;
    }

    pub fn enumerate_windows_sapi_voices() -> Vec<Value> {
        #[cfg(windows)]
        {
            let mut cmd = std::process::Command::new("powershell.exe");
            Self::apply_no_window_flags(&mut cmd);
            cmd.args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-Command",
                "Add-Type -AssemblyName System.Speech; $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; $s.GetInstalledVoices() | Where-Object { $_.Enabled } | ForEach-Object { ($_.VoiceInfo.Name) + '|' + ($_.VoiceInfo.Culture.Name) + '|' + ($_.VoiceInfo.Gender) }; $s.Dispose()",
            ]);
            if let Ok(out) = cmd.output() {
                if out.status.success() {
                    let stdout = String::from_utf8_lossy(&out.stdout);
                    let mut parsed = Vec::new();
                    let mut seen = HashSet::new();
                    for line in stdout.lines() {
                        let parts: Vec<&str> = line.trim().split('|').collect();
                        let name = parts.first().copied().unwrap_or("").trim();
                        if name.is_empty() || !seen.insert(name.to_string()) {
                            continue;
                        }
                        let culture = parts.get(1).copied().unwrap_or("en-US").trim();
                        let gender = parts.get(2).copied().unwrap_or("").trim().to_lowercase();
                        parsed.push(json!({
                            "voice_id": name,
                            "name": name,
                            "display_name": if gender.is_empty() { format!("{name} ({culture})") } else { format!("{name} ({culture}, {gender})") },
                            "accent": culture,
                            "gender": gender,
                            "category": "windows_sapi",
                        }));
                    }
                    if !parsed.is_empty() {
                        return parsed;
                    }
                }
            }
        }
        vec![
            json!({
                "voice_id": "Microsoft David Desktop",
                "name": "Microsoft David Desktop",
                "display_name": "Microsoft David Desktop (en-US, male)",
                "accent": "en-US",
                "gender": "male",
                "category": "windows_sapi",
            }),
            json!({
                "voice_id": "Microsoft Zira Desktop",
                "name": "Microsoft Zira Desktop",
                "display_name": "Microsoft Zira Desktop (en-US, female)",
                "accent": "en-US",
                "gender": "female",
                "category": "windows_sapi",
            }),
        ]
    }

    pub async fn synthesize_windows_native_wav(cleaned_text: &str, voice_id: &str) -> Result<Vec<u8>, String> {
        #[cfg(not(windows))]
        {
            let _ = (cleaned_text, voice_id);
            return Err("windows_native_unsupported_os".into());
        }
        #[cfg(windows)]
        {
            let safe_text: String = cleaned_text
                .chars()
                .filter(|c| !c.is_control() || *c == ' ')
                .take(1200)
                .collect();
            if safe_text.trim().is_empty() {
                return Err("empty".into());
            }
            // Only forward an explicit Windows voice name (ignore ElevenLabs UUIDs/IDs or "default")
            let trimmed_vid = voice_id.trim();
            let safe_voice: String = if trimmed_vid.eq_ignore_ascii_case("default")
                || trimmed_vid.is_empty()
                || (trimmed_vid.len() >= 18 && !trimmed_vid.contains(' '))
            {
                String::new()
            } else {
                trimmed_vid
                    .chars()
                    .filter(|c| c.is_ascii_alphanumeric() || *c == ' ' || *c == '-' || *c == '_')
                    .take(80)
                    .collect()
            };
            let out_path = std::env::temp_dir().join(format!("aether_sapi_{}.wav", Uuid::new_v4().simple()));
            let out_path_str = out_path.to_string_lossy().to_string();
            let res = tokio::task::spawn_blocking(move || {
                let mut cmd = std::process::Command::new("powershell.exe");
                Self::apply_no_window_flags(&mut cmd);
                cmd.env("AETHER_TTS_TEXT", &safe_text)
                    .env("AETHER_TTS_VOICE", &safe_voice)
                    .env("AETHER_TTS_OUT", &out_path_str)
                    .args([
                        "-NoProfile",
                        "-NonInteractive",
                        "-ExecutionPolicy",
                        "Bypass",
                        "-Command",
                        "Add-Type -AssemblyName System.Speech; $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; $v = $env:AETHER_TTS_VOICE; if ($v) { try { $s.SelectVoice($v) } catch {} }; $s.SetOutputToWaveFile($env:AETHER_TTS_OUT); $s.Speak($env:AETHER_TTS_TEXT); $s.Dispose()",
                    ]);
                let output = cmd.output().map_err(|e| format!("windows_native_spawn:{e}"))?;
                let bytes = std::fs::read(&out_path).unwrap_or_default();
                let _ = std::fs::remove_file(&out_path);
                if !output.status.success() || bytes.len() < 44 || !bytes.starts_with(b"RIFF") {
                    let err_txt = String::from_utf8_lossy(&output.stderr).trim().to_string();
                    return Err(if err_txt.is_empty() {
                        "windows_native_synth_failed".to_string()
                    } else {
                        format!("windows_native_synth_failed:{err_txt}")
                    });
                }
                Ok(bytes)
            })
            .await
            .map_err(|e| format!("windows_native_join:{e}"))?;
            res
        }
    }

    pub async fn list_voices(&self, http: &reqwest::Client, cfg: &AetherConfig, provider_override: Option<&str>) -> Value {
        let provider = provider_override.unwrap_or(&cfg.tts_provider).trim().to_lowercase();
        if provider == "windows_native" {
            let cached = self.cached_win_voices.lock().unwrap_or_else(|e| e.into_inner()).clone();
            let voices = if cached.is_empty() {
                let probed = tokio::task::spawn_blocking(Self::enumerate_windows_sapi_voices)
                    .await
                    .unwrap_or_default();
                if !probed.is_empty() {
                    *self.cached_win_voices.lock().unwrap_or_else(|e| e.into_inner()) = probed.clone();
                }
                probed
            } else {
                cached
            };
            return json!({
                "provider": "windows_native",
                "account_connected": true,
                "zero_key_local": true,
                "voices": voices,
                "note": "Offline Windows SAPI Speech Synthesizer ($0 cost, zero account required).",
            });
        }
        if provider == "elevenlabs_direct" {
            if cfg.elevenlabs_api_key.trim().is_empty() {
                let cached = self.cached_direct_voices.lock().unwrap_or_else(|e| e.into_inner()).clone();
                return json!({
                    "provider": "elevenlabs_direct",
                    "account_connected": false,
                    "voices": cached,
                    "note": "Enter your ElevenLabs xi-api-key in Config to load your account voices.",
                });
            }
            match http
                .get("https://api.elevenlabs.io/v1/voices")
                .header("xi-api-key", cfg.elevenlabs_api_key.trim())
                .timeout(std::time::Duration::from_secs(8))
                .send()
                .await
            {
                Ok(r) if r.status().is_success() => {
                    let body: Value = r.json().await.unwrap_or_else(|_| json!({}));
                    let voices = Self::normalize_voices(body["voices"].as_array().map(Vec::as_slice).unwrap_or(&[]));
                    *self.cached_direct_voices.lock().unwrap_or_else(|e| e.into_inner()) = voices.clone();
                    return json!({
                        "provider": "elevenlabs_direct",
                        "account_connected": true,
                        "voices": voices,
                    });
                }
                Ok(r) => {
                    let cached = self.cached_direct_voices.lock().unwrap_or_else(|e| e.into_inner()).clone();
                    return json!({
                        "provider": "elevenlabs_direct",
                        "account_connected": false,
                        "voices": cached,
                        "note": format!("ElevenLabs returned HTTP {}. Check your xi-api-key.", r.status().as_u16()),
                    });
                }
                Err(e) => {
                    let cached = self.cached_direct_voices.lock().unwrap_or_else(|e| e.into_inner()).clone();
                    return json!({
                        "provider": "elevenlabs_direct",
                        "account_connected": false,
                        "voices": cached,
                        "note": format!("Could not reach ElevenLabs API ({e})."),
                    });
                }
            }
        }

        let base = cfg.player2_base_url.trim_end_matches('/');
        if let Ok(r) = http
            .get(format!("{base}/v1/tts/eleven/voices"))
            .header("player2-game-key", &cfg.player2_game_key)
            .header("player2-resource", "voice-tts")
            .timeout(std::time::Duration::from_secs(6))
            .send()
            .await
        {
            if r.status().is_success() {
                let body: Value = r.json().await.unwrap_or_else(|_| json!({}));
                let voices = Self::normalize_voices(body["voices"].as_array().map(Vec::as_slice).unwrap_or(&[]));
                *self.cached_p2_voices.lock().unwrap_or_else(|e| e.into_inner()) = voices.clone();
                return json!({
                    "provider": "player2_elevenlabs",
                    "account_connected": true,
                    "voices": voices,
                });
            }
        }

        let cached = self.cached_p2_voices.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let fallback = if cached.is_empty() {
            vec![json!({
                "voice_id": cfg.elevenlabs_voice_id,
                "name": "Harry",
                "display_name": "Harry (british male)",
                "accent": "british",
                "gender": "male",
                "category": "premade",
            })]
        } else {
            cached
        };
        json!({
            "provider": provider,
            "account_connected": false,
            "voices": fallback,
        })
    }

    pub async fn find_and_set_voice(
        &self,
        http: &reqwest::Client,
        cfg_mtx: &Mutex<AetherConfig>,
        query: &str,
        tts_provider_override: Option<&str>,
    ) -> (bool, String, Value) {
        let cfg_snap = cfg_mtx.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let mut target_prov = tts_provider_override
            .unwrap_or(&cfg_snap.tts_provider)
            .trim()
            .to_lowercase();
        if target_prov == "elevenlabs_direct" && cfg_snap.elevenlabs_api_key.trim().is_empty() {
            return (
                false,
                "Cannot switch to direct ElevenLabs because no API key is configured yet. Staying on Player2.".into(),
                json!({"provider": cfg_snap.tts_provider}),
            );
        }
        if target_prov != "player2_elevenlabs"
            && target_prov != "elevenlabs_direct"
            && target_prov != "windows_native"
        {
            target_prov = if !cfg_snap.elevenlabs_api_key.trim().is_empty() {
                "elevenlabs_direct".into()
            } else {
                "player2_elevenlabs".into()
            };
        }

        let list = self.list_voices(http, &cfg_snap, Some(&target_prov)).await;
        let voices = list["voices"].as_array().cloned().unwrap_or_default();
        if voices.is_empty() {
            return (false, format!("No voices available from {target_prov}."), json!({"provider": target_prov}));
        }

        let q = query.trim().to_lowercase();
        let self_pick = q.is_empty()
            || ["choose", "surprise", "random", "pick", "anything", "whatever", "your choice", "different", "new voice"]
                .iter()
                .any(|k| q.contains(k));

        let chosen = if self_pick {
            let candidates: Vec<&Value> = voices
                .iter()
                .filter(|v| v["voice_id"].as_str() != Some(cfg_snap.elevenlabs_voice_id.as_str()))
                .collect();
            let pool = if candidates.is_empty() {
                voices.iter().collect::<Vec<_>>()
            } else {
                candidates
            };
            let mut rng = rand::thread_rng();
            pool.choose(&mut rng).copied().cloned().unwrap_or_else(|| voices[0].clone())
        } else {
            let want_gender = if ["female", "woman", "lady", "girl", "friday", "cortana"].iter().any(|k| q.contains(k)) {
                Some("female")
            } else if ["male", "man", "guy", "jarvis", "british guy"].iter().any(|k| q.contains(k)) {
                Some("male")
            } else {
                None
            };
            let accents = ["british", "american", "australian", "scottish", "irish", "indian", "french"];
            let want_accent: Option<&str> = if q.contains("uk") || q.contains("english") || q.contains("jarvis") || q.contains("brit") {
                Some("british")
            } else {
                accents.iter().copied().find(|&a| q.contains(a))
            };

            let mut scored: Vec<(i32, &Value)> = voices
                .iter()
                .map(|v| {
                    let vn = v["name"].as_str().unwrap_or("").to_lowercase();
                    let va = v["accent"].as_str().unwrap_or("").to_lowercase();
                    let vg = v["gender"].as_str().unwrap_or("").to_lowercase();
                    let vd = v["display_name"].as_str().unwrap_or("").to_lowercase();
                    let mut s = 0i32;
                    if q == vn || (!vn.is_empty() && q.contains(&vn)) {
                        s += 30;
                    }
                    if let Some(wg) = want_gender {
                        if vg == wg { s += 10; } else if !vg.is_empty() { s -= 10; }
                    }
                    if let Some(wa) = want_accent {
                        if va.contains(wa) || vd.contains(wa) { s += 12; }
                    }
                    for tok in q.split_whitespace().filter(|t| t.len() >= 3) {
                        if vd.contains(tok) { s += 4; }
                    }
                    if v["voice_id"].as_str() != Some(cfg_snap.elevenlabs_voice_id.as_str()) {
                        s += 1;
                    }
                    (s, v)
                })
                .collect();
            scored.sort_by(|a, b| b.0.cmp(&a.0));
            scored.first().map(|x| (*x.1).clone()).unwrap_or_else(|| voices[0].clone())
        };

        let vid = chosen["voice_id"].as_str().unwrap_or(&cfg_snap.elevenlabs_voice_id).to_string();
        let label = chosen["display_name"]
            .as_str()
            .or_else(|| chosen["name"].as_str())
            .unwrap_or(&vid)
            .to_string();

        {
            let mut c = cfg_mtx.lock().unwrap_or_else(|e| e.into_inner());
            c.tts_provider = target_prov.clone();
            c.elevenlabs_voice_id = vid.clone();
            c.save_to_disk();
        }
        (
            true,
            format!("Voice switched to {label} via {target_prov}."),
            json!({
                "voice_id": vid,
                "name": chosen["name"],
                "display_name": label,
                "accent": chosen["accent"],
                "gender": chosen["gender"],
                "tts_provider": target_prov,
            }),
        )
    }

    pub(crate) fn is_transient_tts_status(status: u16) -> bool {
        matches!(status, 429 | 500 | 502 | 503 | 504)
    }

    pub async fn synthesize_mp3(
        &self,
        http: &reqwest::Client,
        cfg: &AetherConfig,
        text: &str,
        voice_id_override: Option<&str>,
    ) -> Result<(Vec<u8>, &'static str), String> {
        let cleaned_str = crate::llm::router::sanitize_for_speech_and_display(text);
        let cleaned = cleaned_str.trim();
        if cleaned.is_empty() {
            return Err("empty".into());
        }
        let prov = cfg.tts_provider.trim().to_lowercase();
        if prov == "browser" {
            return Err("browser_selected".into());
        }
        let vid = voice_id_override.unwrap_or(&cfg.elevenlabs_voice_id).trim();
        if prov == "windows_native" {
            let wav = Self::synthesize_windows_native_wav(cleaned, vid).await?;
            return Ok((wav, "windows_native"));
        }
        if !crate::security::is_valid_voice_id(vid) {
            return Err("invalid_voice_id".into());
        }
        let direct = prov == "elevenlabs_direct";
        if direct && cfg.elevenlabs_api_key.trim().is_empty() {
            return Err("elevenlabs_direct_missing_key".into());
        }

        let base = cfg.player2_base_url.trim_end_matches('/');
        let (url, prov_tag): (String, &'static str) = if direct {
            (
                format!("https://api.elevenlabs.io/v1/text-to-speech/{vid}"),
                "elevenlabs_direct",
            )
        } else {
            (
                format!("{base}/v1/tts/eleven/text-to-speech/{vid}"),
                "player2_elevenlabs",
            )
        };
        let body = if direct {
            json!({
                "text": cleaned,
                "model_id": cfg.elevenlabs_model_id,
                "voice_settings": {"stability": 0.52, "similarity_boost": 0.78, "style": 0.25},
            })
        } else {
            json!({
                "text": cleaned,
                "model_id": cfg.elevenlabs_model_id,
                "voice_settings": {"stability": 0.55, "similarity_boost": 0.78, "speed": 1.04},
            })
        };

        const BACKOFFS_MS: [u64; 3] = [0, 250, 600];
        let mut last_err = String::new();
        for (attempt, &delay_ms) in BACKOFFS_MS.iter().enumerate() {
            if delay_ms > 0 {
                tokio::time::sleep(std::time::Duration::from_millis(delay_ms)).await;
            }
            let mut req = http
                .post(&url)
                .json(&body)
                .timeout(std::time::Duration::from_secs(25));
            req = if direct {
                req.header("Accept", "audio/mpeg")
                    .header("xi-api-key", cfg.elevenlabs_api_key.trim())
            } else {
                req.header("player2-game-key", &cfg.player2_game_key)
                    .header("player2-resource", "voice-tts")
            };

            match req.send().await {
                Ok(r) if r.status().is_success() => {
                    let bytes = match r.bytes().await {
                        Ok(b) => b,
                        Err(e) => {
                            last_err = format!("read_bytes:{e}");
                            continue;
                        }
                    };
                    if !direct && bytes.starts_with(b"{") {
                        if let Ok(v) = serde_json::from_slice::<Value>(&bytes) {
                            if let Some(b64) = v["data"].as_str().and_then(|s| s.split(',').last()) {
                                if let Ok(raw) = B64.decode(b64) {
                                    if !raw.is_empty() {
                                        return Ok((raw, prov_tag));
                                    }
                                }
                            }
                        }
                    }
                    if !bytes.is_empty() {
                        return Ok((bytes.to_vec(), prov_tag));
                    }
                    last_err = format!("{prov_tag}_empty");
                }
                Ok(r) => {
                    let code = r.status().as_u16();
                    last_err = format!("{prov_tag}_http:{code}");
                    if !Self::is_transient_tts_status(code) || attempt + 1 >= BACKOFFS_MS.len() {
                        return Err(last_err);
                    }
                }
                Err(e) => {
                    last_err = format!("{prov_tag}_error:{e}");
                }
            }
        }
        Err(last_err)
    }

    pub async fn transcribe_audio(
        &self,
        http: &reqwest::Client,
        cfg: &AetherConfig,
        audio_bytes: Vec<u8>,
        filename: String,
        content_type: String,
    ) -> Value {
        if audio_bytes.len() < 400 {
            return json!({"ok": true, "text": "", "provider": "player2_whisper"});
        }

        let stt_prompt = format!(
            "{}, {}, Hey {}, Star Citizen, shields, weapons, thrusters, power, quantum.",
            cfg.persona.ai_name.trim(),
            cfg.persona.pilot_name.trim(),
            cfg.persona.ai_name.trim()
        );
        let local_url = cfg.local_whisper_url.trim();
        if !local_url.is_empty() {
            if !crate::security::is_loopback_endpoint(local_url) {
                return json!({
                    "ok": false,
                    "text": "",
                    "provider": "local_whisper_server",
                    "error": "local_whisper_url must target loopback (127.0.0.1 or localhost).",
                });
            }
            let part = match reqwest::multipart::Part::bytes(audio_bytes)
                .file_name(filename)
                .mime_str(&content_type)
            {
                Ok(p) => p,
                Err(e) => return json!({"ok": false, "text": "", "error": e.to_string()}),
            };
            let form = reqwest::multipart::Form::new()
                .part("file", part)
                .text("response_format", "json")
                .text("temperature", "0.0")
                .text("language", "en")
                .text("prompt", stt_prompt.clone());
            let trimmed = local_url.trim_end_matches('/');
            let endpoint = if trimmed.ends_with("/inference")
                || trimmed.ends_with("/audio/transcriptions")
                || trimmed.ends_with("/transcriptions")
            {
                trimmed.to_string()
            } else {
                format!("{trimmed}/inference")
            };
            return match http
                .post(endpoint)
                .multipart(form)
                .timeout(std::time::Duration::from_secs(25))
                .send()
                .await
            {
                Ok(r) if r.status().is_success() => {
                    let v: Value = r.json().await.unwrap_or_else(|_| json!({}));
                    json!({
                        "ok": true,
                        "text": v["text"].as_str().unwrap_or("").trim(),
                        "provider": "local_whisper_server",
                    })
                }
                Ok(r) => json!({
                    "ok": false,
                    "text": "",
                    "error": format!("local_whisper_server HTTP {}", r.status().as_u16()),
                    "provider": "local_whisper_server",
                }),
                Err(e) => json!({
                    "ok": false,
                    "text": "",
                    "error": format!("local_whisper_server unreachable: {e}"),
                    "provider": "local_whisper_server",
                }),
            };
        }

        let data_dir = crate::config::resolve_data_dir();
        let setup = crate::voice::audio_engine::detect_local_whisper_setup(&data_dir, cfg);
        if setup.cli_found && setup.model_found {
            let cli = setup.cli_path.clone();
            let mdl = setup.model_path.clone();
            let dir = data_dir.clone();
            let bytes_clone = audio_bytes.clone();
            let prompt_clone = stt_prompt.clone();
            let cli_res = tokio::task::spawn_blocking(move || {
                crate::voice::audio_engine::transcribe_via_local_whisper_cli(&cli, &mdl, &dir, &bytes_clone, Some(&prompt_clone))
            })
            .await;
            return match cli_res {
                Ok(Ok(txt)) => json!({"ok": true, "text": txt, "provider": "local_whisper_cli"}),
                Ok(Err(e)) => json!({"ok": false, "text": "", "error": e, "provider": "local_whisper_cli"}),
                Err(e) => json!({"ok": false, "text": "", "error": format!("whisper CLI task failed: {e}"), "provider": "local_whisper_cli"}),
            };
        }

        let base = cfg.player2_base_url.trim_end_matches('/');
        let part = match reqwest::multipart::Part::bytes(audio_bytes)
            .file_name(filename)
            .mime_str(&content_type)
        {
            Ok(p) => p,
            Err(e) => return json!({"ok": false, "text": "", "error": e.to_string()}),
        };
        let form = reqwest::multipart::Form::new()
            .part("file", part)
            .text("model", "whisper-1")
            .text("language", "en")
            .text("prompt", stt_prompt);

        match http
            .post(format!("{base}/v1/stt/whisper/audio/transcriptions"))
            .header("player2-game-key", &cfg.player2_game_key)
            .header("player2-resource", "voice-stt")
            .multipart(form)
            .timeout(std::time::Duration::from_secs(25))
            .send()
            .await
        {
            Ok(r) if r.status().is_success() => {
                let v: Value = r.json().await.unwrap_or_else(|_| json!({}));
                json!({"ok": true, "text": v["text"].as_str().unwrap_or("").trim(), "provider": "player2_whisper"})
            }
            Ok(r) => json!({"ok": false, "text": "", "error": format!("Player2 Whisper HTTP {}", r.status().as_u16()), "provider": "player2_whisper"}),
            Err(e) => json!({"ok": false, "text": "", "error": format!("Player2 Whisper unreachable: {e}")}),
        }
    }

    pub async fn start_native_stt(&self, http: &reqwest::Client, cfg: &AetherConfig, timeout_sec: f64) -> Value {
        let base = cfg.player2_base_url.trim_end_matches('/');
        let terms = [
            cfg.persona.ai_name.as_str(),
            cfg.persona.pilot_name.as_str(),
            "Stanton", "Crusader", "Hurston", "MicroTech", "ArcCorp", "Grim HEX", "Quantum", "Spotify",
        ];
        match http
            .post(format!("{base}/v1/stt/start"))
            .header("player2-game-key", &cfg.player2_game_key)
            .header("player2-resource", "voice-stt")
            .json(&json!({"timeout": timeout_sec.clamp(3.0, 60.0), "keyterms": terms}))
            .timeout(std::time::Duration::from_secs(8))
            .send()
            .await
        {
            Ok(r) if r.status().is_success() => json!({"ok": true, "provider": "player2_native_mic"}),
            Ok(r) => json!({"ok": false, "error": format!("Player2 native STT HTTP {}", r.status().as_u16())}),
            Err(e) => json!({"ok": false, "error": format!("Player2 native STT unreachable: {e}")}),
        }
    }

    pub async fn stop_native_stt(&self, http: &reqwest::Client, cfg: &AetherConfig) -> Value {
        let base = cfg.player2_base_url.trim_end_matches('/');
        match http
            .post(format!("{base}/v1/stt/stop"))
            .header("player2-game-key", &cfg.player2_game_key)
            .header("player2-resource", "voice-stt")
            .timeout(std::time::Duration::from_secs(20))
            .send()
            .await
        {
            Ok(r) if r.status().is_success() => {
                let v: Value = r.json().await.unwrap_or_else(|_| json!({}));
                json!({"ok": true, "text": v["text"].as_str().unwrap_or("").trim(), "provider": "player2_native_mic"})
            }
            Ok(r) => json!({"ok": false, "text": "", "error": format!("Player2 native STT stop HTTP {}", r.status().as_u16())}),
            Err(e) => json!({"ok": false, "text": "", "error": format!("Player2 native STT stop error: {e}")}),
        }
    }

    pub async fn probe_player2(&self, http: &reqwest::Client, cfg: &AetherConfig) -> Value {
        let base = cfg.player2_base_url.trim_end_matches('/');
        let hb = self.send_player2_heartbeat(http, cfg).await;
        let online = hb["last_ok"].as_bool().unwrap_or(false);
        let mut joules = Value::Null;
        let mut patron_tier = Value::Null;
        let mut voices_count = 0usize;
        let mut mcp_online = false;
        let mut mcp_server = Value::Null;

        if online {
            if let Ok(rj) = http
                .get(format!("{base}/v1/joules"))
                .header("player2-game-key", &cfg.player2_game_key)
                .timeout(std::time::Duration::from_secs(4))
                .send()
                .await
            {
                if rj.status().is_success() {
                    let jd: Value = rj.json().await.unwrap_or_else(|_| json!({}));
                    joules = jd["joules"].clone();
                    patron_tier = jd["patron_tier"].clone();
                }
            }
            let vr = self.list_voices(http, cfg, Some("player2_elevenlabs")).await;
            voices_count = vr["voices"].as_array().map_or(0, Vec::len);
        }

        if let Ok(rmcp) = http
            .post(&cfg.player2_mcp_url)
            .header("Accept", "application/json, text/event-stream")
            .json(&json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "initialize",
                "params": {
                    "protocolVersion": "2025-03-26",
                    "capabilities": {},
                    "clientInfo": {"name": "aether", "version": "0.10.0"},
                }
            }))
            .timeout(std::time::Duration::from_secs(3))
            .send()
            .await
        {
            if rmcp.status().is_success() {
                mcp_online = true;
                let mv: Value = rmcp.json().await.unwrap_or_else(|_| json!({}));
                let sname = mv["result"]["serverInfo"]["name"].as_str().unwrap_or("player2");
                let sver = mv["result"]["serverInfo"]["version"].as_str().unwrap_or("?");
                mcp_server = json!(format!("{sname} v{sver}"));
            }
        }

        let result = json!({
            "api_online": online,
            "base_url": base,
            "mod_id": cfg.player2_game_key,
            "client_version": hb["client_version"],
            "heartbeat": hb,
            "joules": joules,
            "patron_tier": patron_tier,
            "elevenlabs_voices_count": voices_count,
            "mcp_online": mcp_online,
            "mcp_server": mcp_server,
        });
        *self.cached_probe.lock().unwrap_or_else(|e| e.into_inner()) = Some(result.clone());
        result
    }

    pub async fn probe_elevenlabs_subscription(&self, http: &reqwest::Client, cfg: &AetherConfig) -> Value {
        if cfg.elevenlabs_api_key.trim().is_empty() {
            return json!({
                "connected": false,
                "auth_method": "xi-api-key (DPAPI encrypted) or Player2 OAuth Proxy",
                "note": "No direct ElevenLabs key set. Click 'Get Key on ElevenLabs' or use Player2's OAuth proxy.",
            });
        }
        match http
            .get("https://api.elevenlabs.io/v1/user/subscription")
            .header("xi-api-key", cfg.elevenlabs_api_key.trim())
            .timeout(std::time::Duration::from_secs(7))
            .send()
            .await
        {
            Ok(r) if r.status().is_success() => {
                let d: Value = r.json().await.unwrap_or_else(|_| json!({}));
                json!({
                    "connected": true,
                    "tier": d["tier"].as_str().unwrap_or("active"),
                    "character_count": d["character_count"].as_u64().unwrap_or(0),
                    "character_limit": d["character_limit"].as_u64().unwrap_or(0),
                    "status": d["status"].as_str().unwrap_or("active"),
                })
            }
            Ok(r) => json!({"connected": false, "note": format!("ElevenLabs rejected key (HTTP {}).", r.status().as_u16())}),
            Err(e) => json!({"connected": false, "note": format!("ElevenLabs unreachable ({e}).")}),
        }
    }
}
