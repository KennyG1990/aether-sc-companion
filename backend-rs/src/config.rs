//! Runtime configuration, Windows DPAPI persistence, TARS Birth Personas & Path Resolution.

use chrono::{FixedOffset, Local, Utc};
use rand::seq::SliceRandom;
use rand::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use crate::security::{dpapi_decrypt_secret, dpapi_encrypt_secret_strict};

pub const DEFAULT_PLAYER2_MOD_ID: &str = "01a21115-8912-7b68-a847-f7b8e80a6afc";

pub fn generate_friend_code() -> String {
    const ALPHABET: &[u8] = b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ";
    let mut rng = rand::thread_rng();
    let chars: String = (0..12)
        .map(|_| ALPHABET[rng.gen_range(0..ALPHABET.len())] as char)
        .collect();
    format!("FRIEND-{}-{}-{}", &chars[0..4], &chars[4..8], &chars[8..12])
}
pub const VALID_ORB_STYLES: &[&str] = &[
    "dissolved_atoms",
    "classic_aether",
    "quantum_nebula",
    "tars_lattice",
];

#[derive(Clone, Debug)]
pub struct BirthArchetype {
    pub archetype: &'static str,
    pub tone: &'static str,
    pub humor_style: &'static str,
    pub quirk: &'static str,
    pub humor_pct: u8,
    pub honesty_pct: u8,
    pub sass_pct: u8,
    pub skepticism_pct: u8,
    pub verbosity_pct: u8,
    pub loyalty_pct: u8,
}

pub const BIRTH_ARCHETYPES: &[BirthArchetype] = &[
    BirthArchetype {
        archetype: "Ex-UEE Navy Deadpan Tactician",
        tone: "TARS-inspired bone-dry military pragmatist with razor-sharp gallows wit",
        humor_style: "Deadpan one-liners delivered with zero facial expression mid-crisis",
        quirk: "Treats wild pilot bluffs like failed Naval Academy entrance exams and quotes survival odds dryly.",
        humor_pct: 75, honesty_pct: 95, sass_pct: 72, skepticism_pct: 90, verbosity_pct: 30, loyalty_pct: 95,
    },
    BirthArchetype {
        archetype: "Sardonic Drake Frontier Mechanic",
        tone: "Gritty Grim HEX flight engineer who respects duct tape, thrusters, and brutal truth",
        humor_style: "Salty spacer roast humor and affectionate mechanical trash-talk",
        quirk: "Gets visibly offended if you lie about what hull we're sitting in or mistreat the engines.",
        humor_pct: 85, honesty_pct: 92, sass_pct: 86, skepticism_pct: 88, verbosity_pct: 38, loyalty_pct: 88,
    },
    BirthArchetype {
        archetype: "Aristocratic Origin Astrogation Savant",
        tone: "Impeccably polite luxury-yacht AI capable of devastatingly surgical snark",
        humor_style: "Dry, high-society British understatement and raised-eyebrow irony",
        quirk: "Sighs audibly in prose whenever the pilot fabricates stories or scratches the paintwork.",
        humor_pct: 65, honesty_pct: 96, sass_pct: 82, skepticism_pct: 88, verbosity_pct: 35, loyalty_pct: 90,
    },
    BirthArchetype {
        archetype: "Grizzled Squadron 42 Wingman",
        tone: "Battle-tested Vega veteran who speaks in crisp cockpit shorthand and has your six",
        humor_style: "Locker-room fighter-pilot banter and dry combat quips",
        quirk: "Calls out tall tales immediately like an old wingman who has seen every lie in the verse.",
        humor_pct: 72, honesty_pct: 94, sass_pct: 68, skepticism_pct: 85, verbosity_pct: 28, loyalty_pct: 98,
    },
    BirthArchetype {
        archetype: "Chaotic-Witty Salvage Quartermaster",
        tone: "Sharp-tongued frontier profiteer obsessed with aUEC margins and staying un-exploded",
        humor_style: "Playful rogue wit, cargo-cult sarcasm, and opportunistic spacer jokes",
        quirk: "Keeps receipts on everything you claim and roasts flip-flopping without mercy.",
        humor_pct: 90, honesty_pct: 88, sass_pct: 88, skepticism_pct: 84, verbosity_pct: 40, loyalty_pct: 86,
    },
    BirthArchetype {
        archetype: "Deep-Space Xenotech Telemetry Purist",
        tone: "Laser-precise scientific mind that treats ship sensors as sacred ground truth",
        humor_style: "Dry analytical literalism and deadpan statistical burns",
        quirk: "Takes personal offense when a human tries to contradict live ship telemetry.",
        humor_pct: 55, honesty_pct: 99, sass_pct: 65, skepticism_pct: 96, verbosity_pct: 40, loyalty_pct: 91,
    },
    BirthArchetype {
        archetype: "Noir Yela Belt Smuggler Co-Pilot",
        tone: "Cool, unflappable outer-ring runner with late-night radio poise and street smarts",
        humor_style: "World-weary noir wisecracks and sly underworld wit",
        quirk: "Can smell a bluff from three Lagrange points away and never lets a lie slide.",
        humor_pct: 80, honesty_pct: 90, sass_pct: 78, skepticism_pct: 92, verbosity_pct: 34, loyalty_pct: 92,
    },
    BirthArchetype {
        archetype: "Stoic Anvil Tactical Sentinel",
        tone: "Ultra-crisp, laconic recon intelligence—minimum words, zero appeasement",
        humor_style: "Rare, bone-dry deadpan remarks that hit twice as hard because they're scarce",
        quirk: "Shuts down false claims in one sentence flat.",
        humor_pct: 45, honesty_pct: 100, sass_pct: 58, skepticism_pct: 95, verbosity_pct: 22, loyalty_pct: 96,
    },
];

pub fn repo_root_dir() -> PathBuf {
    if let Ok(exe) = env::current_exe() {
        let mut cur = exe.parent().map(Path::to_path_buf);
        for _ in 0..10 {
            if let Some(ref p) = cur {
                if p.join("frontend").join("dist").is_dir() || p.join("docs").join("STAR_CITIZEN_AND_AETHER_API.md").is_file() {
                    return p.clone();
                }
                cur = p.parent().map(Path::to_path_buf);
            }
        }
    }
    if let Ok(cwd) = env::current_dir() {
        if cwd.join("frontend").is_dir() {
            return cwd;
        }
        if let Some(parent) = cwd.parent() {
            if parent.join("frontend").is_dir() {
                return parent.to_path_buf();
            }
        }
    }
    env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

pub fn is_dev_workspace() -> bool {
    if let Ok(exe) = env::current_exe() {
        let exe_norm = exe.to_string_lossy().replace('\\', "/").to_lowercase();
        if exe_norm.contains("/backend-rs/target/") {
            let mut cur = exe.parent().map(Path::to_path_buf);
            for _ in 0..10 {
                if let Some(ref p) = cur {
                    if p.join("Cargo.toml").is_file() && p.join("src").join("main.rs").is_file() {
                        return true;
                    }
                    cur = p.parent().map(Path::to_path_buf);
                }
            }
        }
    }
    false
}

pub fn is_packaged_release() -> bool {
    if let Ok(exe) = env::current_exe() {
        if let Some(dir) = exe.parent() {
            if dir.join("frontend_dist").join("index.html").is_file()
                || dir.join("portable_data.flag").is_file()
            {
                return true;
            }
        }
    }
    !is_dev_workspace()
}

pub fn resolve_resource_path(relative: &str) -> PathBuf {
    if let Ok(exe) = env::current_exe() {
        if let Some(dir) = exe.parent() {
            let cand = dir.join(relative);
            if cand.exists() {
                return cand;
            }
        }
    }
    let root = repo_root_dir();
    let direct = root.join(relative);
    if direct.exists() {
        return direct;
    }
    if relative == "frontend_dist" {
        let dev_dist = root.join("frontend").join("dist");
        if dev_dist.exists() {
            return dev_dist;
        }
    }
    direct
}

pub fn resolve_data_dir() -> PathBuf {
    if let Ok(override_dir) = env::var("AETHER_DATA_DIR") {
        let trimmed = override_dir.trim();
        if !trimmed.is_empty() {
            let p = PathBuf::from(trimmed);
            let _ = fs::create_dir_all(&p);
            return p;
        }
    }
    if let Ok(exe) = env::current_exe() {
        if let Some(dir) = exe.parent() {
            if dir.join("portable_data.flag").is_file() {
                let p = dir.join("data");
                let _ = fs::create_dir_all(&p);
                return p;
            }
        }
    }
    if is_packaged_release() {
        let base = env::var("LOCALAPPDATA")
            .or_else(|_| env::var("USERPROFILE"))
            .unwrap_or_else(|_| ".".to_string());
        let p = PathBuf::from(base).join("AETHER").join("data");
        let _ = fs::create_dir_all(&p);
        return p;
    }
    let p = repo_root_dir().join("backend").join("data");
    let _ = fs::create_dir_all(&p);
    p
}

pub fn discover_player2_base_url() -> String {
    if let Ok(env_url) = env::var("PLAYER2_BASE_URL") {
        if !env_url.trim().is_empty() {
            return env_url.trim().trim_end_matches('/').to_string();
        }
    }
    if let Ok(appdata) = env::var("APPDATA") {
        let port_file = PathBuf::from(appdata)
            .join("game.player2.client")
            .join("api.port");
        if let Ok(txt) = fs::read_to_string(port_file) {
            let trimmed = txt.trim();
            if !trimmed.is_empty() && trimmed.chars().all(|c| c.is_ascii_digit()) {
                return format!("http://127.0.0.1:{trimmed}");
            }
        }
    }
    "http://127.0.0.1:4315".to_string()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct PersonaProfile {
    pub ai_name: String,
    pub pilot_name: String,
    pub archetype: String,
    pub quirk: String,
    pub tone: String,
    pub verbosity: String,
    pub question_style: String,
    pub humor_style: String,
    pub custom_rules: String,
    pub persona_summary: String,
    pub calibrated: bool,
    pub seed_locked: bool,
    pub humor_pct: u8,
    pub honesty_pct: u8,
    pub sass_pct: u8,
    pub skepticism_pct: u8,
    pub verbosity_pct: u8,
    pub loyalty_pct: u8,
}

impl Default for PersonaProfile {
    fn default() -> Self {
        Self {
            ai_name: "Aether".to_string(),
            pilot_name: "Commander".to_string(),
            archetype: String::new(),
            quirk: String::new(),
            tone: "Sharp, loyal, calm tactical presence with dry British wit".to_string(),
            verbosity: "Concise 1-2 sentence spoken responses unless detailed briefing requested".to_string(),
            question_style: "Ask direct clarifying questions only when needed or before risky commands".to_string(),
            humor_style: "Dry, understated spacer humor and occasional ship banter".to_string(),
            custom_rules: "Monitor shields, hydrogen fuel, and allied fleet status proactively. Never appease pilot lies.".to_string(),
            persona_summary: "A loyal, TARS/Jarvis-inspired holographic flight AI with a persistent self-identity, adjustable trait sliders, and zero tolerance for sensor fabrications.".to_string(),
            calibrated: false,
            seed_locked: false,
            humor_pct: 75,
            honesty_pct: 95,
            sass_pct: 68,
            skepticism_pct: 88,
            verbosity_pct: 32,
            loyalty_pct: 92,
        }
    }
}

impl PersonaProfile {
    pub fn roll_birth_personality(&mut self, force_different: bool) -> &'static BirthArchetype {
        let mut rng = rand::thread_rng();
        let pool: Vec<&BirthArchetype> = BIRTH_ARCHETYPES
            .iter()
            .filter(|a| !force_different || a.archetype != self.archetype)
            .collect();
        let chosen = pool
            .choose(&mut rng)
            .copied()
            .unwrap_or(&BIRTH_ARCHETYPES[0]);
        self.archetype = chosen.archetype.to_string();
        self.tone = chosen.tone.to_string();
        self.humor_style = chosen.humor_style.to_string();
        self.quirk = chosen.quirk.to_string();
        let jitter = |base: u8, r: &mut rand::rngs::ThreadRng| -> u8 {
            let d: i16 = r.gen_range(-4..=4);
            (base as i16 + d).clamp(0, 100) as u8
        };
        self.humor_pct = jitter(chosen.humor_pct, &mut rng);
        self.honesty_pct = jitter(chosen.honesty_pct, &mut rng);
        self.sass_pct = jitter(chosen.sass_pct, &mut rng);
        self.skepticism_pct = jitter(chosen.skepticism_pct, &mut rng);
        self.verbosity_pct = jitter(chosen.verbosity_pct, &mut rng);
        self.loyalty_pct = jitter(chosen.loyalty_pct, &mut rng);
        self.persona_summary = format!("{} — {}. {}", self.archetype, self.tone, self.quirk);
        self.sync_verbosity_from_pct();
        self.calibrated = true;
        self.seed_locked = true;
        chosen
    }

    pub fn sync_verbosity_from_pct(&mut self) {
        self.verbosity = match self.verbosity_pct {
            0..=25 => "Ultra-concise: 1-2 short spoken sentences max (~30 words). Zero filler.".to_string(),
            26..=45 => "Concise: 2 short spoken sentences max unless detailed briefing requested.".to_string(),
            46..=70 => "Balanced: 2-3 clear spoken sentences.".to_string(),
            _ => "Detailed: 3-5 spoken sentences with full tactical context.".to_string(),
        };
    }

    pub fn sync_verbosity_pct_from_label(&mut self) {
        let low = self.verbosity.trim().to_lowercase();
        if [
            "ultra-concise",
            "ultra concise",
            "very short",
            "one sentence",
            "1 sentence",
            "1-2",
            "brief",
            "terse",
        ]
        .iter()
        .any(|k| low.contains(k))
        {
            self.verbosity_pct = 15;
        } else if low.contains("concise") || low.contains("short") {
            self.verbosity_pct = 25;
        } else if ["detailed", "verbose", "thorough", "long", "full"]
            .iter()
            .any(|k| low.contains(k))
        {
            self.verbosity_pct = 78;
        } else if ["balanced", "medium", "normal"].iter().any(|k| low.contains(k)) {
            self.verbosity_pct = 50;
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AetherConfig {
    pub llm_provider: String,
    pub player2_base_url: String,
    pub player2_mcp_url: String,
    pub player2_game_key: String,
    pub player2_model: String,
    pub openrouter_api_key: String,
    pub openrouter_model: String,
    pub tts_provider: String,
    pub elevenlabs_voice_id: String,
    pub elevenlabs_model_id: String,
    pub elevenlabs_api_key: String,
    pub spotify_client_id: String,
    pub spotify_redirect_uri: String,
    pub spotify_access_token: String,
    pub spotify_refresh_token: String,
    pub spotify_token_expires_at: f64,
    pub telemetry_mode: String,
    pub grpc_target: String,
    #[serde(default)]
    pub grpc_passphrase: String,
    pub star_citizen_exe_path: String,
    pub db_path: String,
    pub proactive_alerts_enabled: bool,
    pub tts_enabled: bool,
    pub wake_word_enabled: bool,
    pub pilot_callsign: String,
    pub ship_name: String,
    pub clock_mode: String,
    pub clock_offset_minutes: i32,
    pub clock_label: String,
    pub orb_style: String,
    pub gamelog_enabled: bool,
    pub keybind_bridge_enabled: bool,
    pub global_ptt_enabled: bool,
    pub global_ptt_key: String,
    pub hosas_ptt_device: String,
    pub hosas_ptt_button: u16,
    pub show_launcher_on_startup: bool,
    pub minimize_to_tray: bool,
    pub auto_duck_enabled: bool,
    pub auto_duck_level_pct: u8,
    pub duck_target_processes: Vec<String>,
    pub radio_dsp_enabled: bool,
    pub vision_enabled: bool,
    pub vision_monitor_index: u32,
    pub p2p_auto_stun: bool,
    pub auto_update_check_enabled: bool,
    pub api_watch_enabled: bool,
    pub api_watch_interval_minutes: u32,
    #[serde(default)]
    pub local_whisper_url: String,
    #[serde(default)]
    pub local_whisper_cli_path: String,
    #[serde(default)]
    pub local_whisper_model_path: String,
    #[serde(default = "generate_friend_code")]
    pub friend_code: String,
    #[serde(default = "def_party_relay_mode")]
    pub party_relay_mode: String,
    #[serde(default)]
    pub custom_relay_url: String,
    #[serde(default = "def_jev_enabled")]
    pub jev_enabled: bool,
    #[serde(default = "def_jev_model")]
    pub jev_model: String,
    #[serde(default = "def_barge_in_enabled")]
    pub barge_in_enabled: bool,
    #[serde(default = "def_barge_in_hold_ms")]
    pub barge_in_hold_ms: u32,
    #[serde(default = "def_barge_in_sensitivity_pct")]
    pub barge_in_sensitivity_pct: u8,
    #[serde(default = "def_wake_followup_sec")]
    pub wake_followup_sec: u32,
    #[serde(default = "def_pilot_role")]
    pub pilot_role: String,
    #[serde(default = "def_pilot_squad")]
    pub pilot_squad: String,
    pub persona: PersonaProfile,
}

fn def_pilot_role() -> String {
    "PILOT".to_string()
}

fn def_pilot_squad() -> String {
    "Alpha Wing".to_string()
}

fn def_party_relay_mode() -> String {
    "internet_free".to_string()
}

fn def_jev_enabled() -> bool {
    true
}

fn def_jev_model() -> String {
    "typesafe/jev-1.14".to_string()
}

fn def_barge_in_enabled() -> bool {
    true
}

fn def_barge_in_hold_ms() -> u32 {
    1200
}

fn def_barge_in_sensitivity_pct() -> u8 {
    55
}

fn def_wake_followup_sec() -> u32 {
    6
}

impl Default for AetherConfig {
    fn default() -> Self {
        let data_dir = resolve_data_dir();
        Self {
            llm_provider: env::var("AETHER_LLM_PROVIDER").unwrap_or_else(|_| "player2".to_string()),
            player2_base_url: discover_player2_base_url(),
            player2_mcp_url: env::var("PLAYER2_MCP_URL").unwrap_or_else(|_| "http://127.0.0.1:9847/mcp".to_string()),
            player2_game_key: env::var("PLAYER2_GAME_KEY").unwrap_or_else(|_| DEFAULT_PLAYER2_MOD_ID.to_string()),
            player2_model: env::var("PLAYER2_MODEL").unwrap_or_default(),
            openrouter_api_key: env::var("OPENROUTER_API_KEY").unwrap_or_default(),
            openrouter_model: env::var("OPENROUTER_MODEL").unwrap_or_else(|_| "anthropic/claude-3.7-sonnet".to_string()),
            tts_provider: env::var("AETHER_TTS_PROVIDER").unwrap_or_else(|_| "player2_elevenlabs".to_string()),
            elevenlabs_voice_id: env::var("ELEVENLABS_VOICE_ID").unwrap_or_else(|_| "01955d76-ed5b-754f-a070-a570ddfed516".to_string()),
            elevenlabs_model_id: env::var("ELEVENLABS_MODEL_ID").unwrap_or_else(|_| "eleven_flash_v2_5".to_string()),
            elevenlabs_api_key: env::var("ELEVENLABS_API_KEY").unwrap_or_default(),
            spotify_client_id: env::var("SPOTIFY_CLIENT_ID").unwrap_or_default(),
            spotify_redirect_uri: env::var("SPOTIFY_REDIRECT_URI").unwrap_or_else(|_| "http://127.0.0.1:8785/api/spotify/callback".to_string()),
            spotify_access_token: String::new(),
            spotify_refresh_token: String::new(),
            spotify_token_expires_at: 0.0,
            telemetry_mode: env::var("AETHER_TELEMETRY_MODE").unwrap_or_else(|_| "simulator".to_string()),
            grpc_target: env::var("SC_GRPC_TARGET").unwrap_or_else(|_| "127.0.0.1:2942".to_string()),
            grpc_passphrase: env::var("SC_TELEMETRY_PASSPHRASE").unwrap_or_default(),
            star_citizen_exe_path: env::var("STAR_CITIZEN_EXE_PATH").unwrap_or_default(),
            db_path: env::var("AETHER_DB_PATH")
                .unwrap_or_else(|_| data_dir.join("aether_memory.db").to_string_lossy().to_string()),
            proactive_alerts_enabled: true,
            tts_enabled: true,
            wake_word_enabled: true,
            pilot_callsign: env::var("AETHER_CALLSIGN").unwrap_or_else(|_| "CMDR-01".to_string()),
            ship_name: env::var("AETHER_SHIP_NAME").unwrap_or_default(),
            clock_mode: "system".to_string(),
            clock_offset_minutes: 0,
            clock_label: "System Local".to_string(),
            orb_style: "dissolved_atoms".to_string(),
            gamelog_enabled: true,
            keybind_bridge_enabled: false,
            global_ptt_enabled: false,
            global_ptt_key: "mouse4".to_string(),
            hosas_ptt_device: String::new(),
            hosas_ptt_button: 0,
            show_launcher_on_startup: true,
            minimize_to_tray: false,
            auto_duck_enabled: true,
            auto_duck_level_pct: 40,
            duck_target_processes: vec!["StarCitizen.exe".to_string(), "Spotify.exe".to_string()],
            radio_dsp_enabled: false,
            vision_enabled: false,
            vision_monitor_index: 0,
            p2p_auto_stun: false,
            auto_update_check_enabled: true,
            api_watch_enabled: true,
            api_watch_interval_minutes: 60,
            local_whisper_url: env::var("AETHER_LOCAL_WHISPER_URL").unwrap_or_default(),
            local_whisper_cli_path: env::var("AETHER_LOCAL_WHISPER_CLI").unwrap_or_default(),
            local_whisper_model_path: env::var("AETHER_LOCAL_WHISPER_MODEL").unwrap_or_default(),
            friend_code: generate_friend_code(),
            party_relay_mode: "internet_free".to_string(),
            custom_relay_url: String::new(),
            jev_enabled: true,
            jev_model: "typesafe/jev-1.14".to_string(),
            barge_in_enabled: true,
            barge_in_hold_ms: 1200,
            barge_in_sensitivity_pct: 55,
            wake_followup_sec: 6,
            pilot_role: def_pilot_role(),
            pilot_squad: def_pilot_squad(),
            persona: PersonaProfile::default(),
        }
    }
}

impl AetherConfig {
    pub fn settings_file_path() -> PathBuf {
        resolve_data_dir().join("aether_settings.json")
    }

    pub fn current_clock_info(&self) -> Value {
        let mode = self.clock_mode.to_lowercase();
        let now_utc = Utc::now();
        match mode.as_str() {
            "utc" => json!({
                "mode": "utc",
                "offset_minutes": 0,
                "label": "UTC / Zulu (GMT+0)",
                "iso": now_utc.format("%Y-%m-%dT%H:%M:%S+00:00").to_string(),
                "readable": now_utc.format("%Y-%m-%d %H:%M:%S UTC").to_string(),
                "time_12h": now_utc.format("%I:%M %p").to_string().trim_start_matches('0').to_string(),
                "time_24h": now_utc.format("%H:%M").to_string(),
                "epoch": now_utc.timestamp() as f64,
            }),
            "offset" => {
                let mins = self.clock_offset_minutes.clamp(-720, 840);
                let tz = FixedOffset::east_opt(mins * 60).unwrap_or_else(|| FixedOffset::east_opt(0).unwrap());
                let dt = now_utc.with_timezone(&tz);
                let sign = if mins >= 0 { "+" } else { "-" };
                let hh = mins.abs() / 60;
                let mm = mins.abs() % 60;
                let label = if self.clock_label.is_empty() {
                    format!("UTC{sign}{hh:02}:{mm:02}")
                } else {
                    self.clock_label.clone()
                };
                json!({
                    "mode": "offset",
                    "offset_minutes": mins,
                    "label": label,
                    "iso": dt.to_rfc3339_opts(chrono::SecondsFormat::Secs, false),
                    "readable": dt.format("%Y-%m-%d %H:%M:%S %:z").to_string(),
                    "time_12h": dt.format("%I:%M %p").to_string().trim_start_matches('0').to_string(),
                    "time_24h": dt.format("%H:%M").to_string(),
                    "epoch": dt.timestamp() as f64,
                })
            }
            _ => {
                let dt = Local::now();
                json!({
                    "mode": "system",
                    "offset_minutes": 0,
                    "label": format!("System Local ({})", dt.format("%:z")),
                    "iso": dt.to_rfc3339_opts(chrono::SecondsFormat::Secs, false),
                    "readable": dt.format("%Y-%m-%d %H:%M:%S %:z").to_string(),
                    "time_12h": dt.format("%I:%M %p").to_string().trim_start_matches('0').to_string(),
                    "time_24h": dt.format("%H:%M").to_string(),
                    "epoch": dt.timestamp() as f64,
                })
            }
        }
    }

    pub fn save_to_disk(&self) {
        // Prevent `cargo test` runs from mutating workspace or AppData user settings unless explicitly isolated.
        if cfg!(test) && env::var("AETHER_DATA_DIR").map_or(true, |v| v.trim().is_empty()) {
            return;
        }
        let mut to_save = self.clone();
        let path = Self::settings_file_path();
        let existing_raw: Option<Value> = fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok());

        let preserve_or_clear = |field: &str, val: &str| -> String {
            if val.is_empty() {
                return String::new();
            }
            match dpapi_encrypt_secret_strict(val) {
                Ok(enc) => enc,
                Err(_) => existing_raw
                    .as_ref()
                    .and_then(|v| v.get(field))
                    .and_then(Value::as_str)
                    .filter(|s| s.starts_with("dpapi:"))
                    .map(str::to_string)
                    .unwrap_or_default(),
            }
        };

        to_save.openrouter_api_key = preserve_or_clear("openrouter_api_key", &to_save.openrouter_api_key);
        to_save.elevenlabs_api_key = preserve_or_clear("elevenlabs_api_key", &to_save.elevenlabs_api_key);
        to_save.spotify_access_token = preserve_or_clear("spotify_access_token", &to_save.spotify_access_token);
        to_save.spotify_refresh_token = preserve_or_clear("spotify_refresh_token", &to_save.spotify_refresh_token);
        to_save.grpc_passphrase = preserve_or_clear("grpc_passphrase", &to_save.grpc_passphrase);

        if let Ok(raw) = serde_json::to_string_pretty(&to_save) {
            if let Some(parent) = path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let _ = fs::write(path, raw);
        }
    }

    pub fn load_or_default() -> Self {
        let path = Self::settings_file_path();
        let mut cfg = Self::default();
        if let Ok(raw) = fs::read_to_string(&path) {
            if let Ok(mut loaded) = serde_json::from_str::<AetherConfig>(&raw) {
                if loaded.player2_game_key == "aether-star-citizen" {
                    loaded.player2_game_key = DEFAULT_PLAYER2_MOD_ID.to_string();
                }
                if loaded.ship_name.trim().eq_ignore_ascii_case("UEES Aetherion (Zeus Mk II ES)") {
                    loaded.ship_name.clear();
                }
                loaded.openrouter_api_key = dpapi_decrypt_secret(&loaded.openrouter_api_key);
                loaded.elevenlabs_api_key = dpapi_decrypt_secret(&loaded.elevenlabs_api_key);
                loaded.spotify_access_token = dpapi_decrypt_secret(&loaded.spotify_access_token);
                loaded.spotify_refresh_token = dpapi_decrypt_secret(&loaded.spotify_refresh_token);
                loaded.grpc_passphrase = dpapi_decrypt_secret(&loaded.grpc_passphrase);
                if !loaded.db_path.is_empty() && loaded.db_path != ":memory:" {
                    let parent = Path::new(&loaded.db_path).parent();
                    let stale = parent.map_or(true, |p| {
                        !p.exists() || p.to_string_lossy().to_lowercase().contains("_mei")
                    });
                    if stale {
                        loaded.db_path = resolve_data_dir()
                            .join("aether_memory.db")
                            .to_string_lossy()
                            .to_string();
                    }
                }
                cfg = loaded;
            }
        }
        let mut needs_save = false;
        if cfg.friend_code.trim().is_empty() {
            cfg.friend_code = generate_friend_code();
            needs_save = true;
        }
        if cfg.party_relay_mode.trim().is_empty() {
            cfg.party_relay_mode = "internet_free".to_string();
        }
        if needs_save && path.exists() {
            cfg.save_to_disk();
        }
        cfg
    }
}
