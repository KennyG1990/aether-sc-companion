//! AETHER Spotify Connector — Dual-Mode (Official OAuth 2.0 PKCE + Strictly Guarded Windows URI / Media Keys).

use crate::config::AetherConfig;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use once_cell::sync::Lazy;
use rand::RngCore;
use regex::Regex;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use url::Url;

const SPOTIFY_SCOPES: &str = "user-modify-playback-state user-read-playback-state user-read-currently-playing";
static SAFE_SPOTIFY_URI_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"^spotify:(?:(?:track|album|playlist|artist|show|episode):[A-Za-z0-9]{22})?$").unwrap());

fn now_epoch() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

#[derive(Default)]
pub struct SpotifyController {
    pending_verifiers: Mutex<HashMap<String, (String, f64)>>,
}

impl SpotifyController {
    pub fn validate_spotify_uri(uri: &str) -> Result<String, String> {
        let clean = uri.trim();
        let target = if clean.is_empty() { "spotify:" } else { clean };
        if !(SAFE_SPOTIFY_URI_RE.is_match(target) || target.starts_with("spotify:search:")) {
            return Err("Rejected unsafe Spotify URI protocol/format.".into());
        }
        if target
            .chars()
            .any(|c| matches!(c, '"' | '\'' | ' ' | '\r' | '\n' | '\t' | '\0' | '&' | '|' | ';' | '`' | '$'))
        {
            return Err("Rejected Spotify URI containing shell metacharacters or unencoded whitespace.".into());
        }
        Ok(target.to_string())
    }

    pub fn launch_local_uri(uri: &str) -> Result<String, String> {
        let valid = Self::validate_spotify_uri(uri)?;
        #[cfg(windows)]
        {
            use windows_sys::Win32::UI::Shell::ShellExecuteW;
            use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
            let op: Vec<u16> = "open\0".encode_utf16().collect();
            let target_w: Vec<u16> = format!("{valid}\0").encode_utf16().collect();
            let h = unsafe {
                ShellExecuteW(
                    std::ptr::null_mut(),
                    op.as_ptr(),
                    target_w.as_ptr(),
                    std::ptr::null(),
                    std::ptr::null(),
                    SW_SHOWNORMAL,
                )
            };
            if (h as isize) > 32 {
                return Ok(format!("Launched local Spotify URI ({valid})."));
            }
            return Err("Could not launch local Spotify app. Is Spotify Desktop installed?".into());
        }
        #[cfg(not(windows))]
        {
            Err("Local Spotify URI launch is configured for Windows.".into())
        }
    }

    pub fn send_media_key(cmd: &str) -> bool {
        #[cfg(windows)]
        {
            use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
                keybd_event, KEYEVENTF_KEYUP, VK_MEDIA_NEXT_TRACK, VK_MEDIA_PLAY_PAUSE,
                VK_MEDIA_PREV_TRACK,
            };
            let vk = match cmd {
                "next" => VK_MEDIA_NEXT_TRACK as u8,
                "previous" => VK_MEDIA_PREV_TRACK as u8,
                _ => VK_MEDIA_PLAY_PAUSE as u8,
            };
            unsafe {
                keybd_event(vk, 0, 0, 0);
                keybd_event(vk, 0, KEYEVENTF_KEYUP, 0);
            }
            return true;
        }
        #[cfg(not(windows))]
        {
            let _ = cmd;
            false
        }
    }

    pub fn effective_redirect_uri(cfg: &AetherConfig, bound_port: u16) -> String {
        let configured = cfg.spotify_redirect_uri.trim();
        if configured.is_empty() || (bound_port > 0 && configured.contains("127.0.0.1:8785")) {
            let p = if bound_port > 0 { bound_port } else { 8785 };
            format!("http://127.0.0.1:{p}/api/spotify/callback")
        } else {
            configured.to_string()
        }
    }

    pub fn status_json(cfg: &AetherConfig, bound_port: u16) -> Value {
        let connected = !cfg.spotify_client_id.trim().is_empty()
            && (!cfg.spotify_access_token.is_empty() || !cfg.spotify_refresh_token.is_empty());
        json!({
            "mode": if connected { "spotify_web_api" } else { "local_launcher" },
            "oauth_connected": connected,
            "client_id_set": !cfg.spotify_client_id.trim().is_empty(),
            "redirect_uri": Self::effective_redirect_uri(cfg, bound_port),
            "platform": std::env::consts::OS,
        })
    }

    pub fn build_auth_url(&self, cfg: &AetherConfig, bound_port: u16) -> Value {
        let redirect_uri = Self::effective_redirect_uri(cfg, bound_port);
        if cfg.spotify_client_id.trim().is_empty() {
            return json!({
                "ok": false,
                "error": "Enter your Spotify Client ID in Config first (free at developer.spotify.com/dashboard).",
                "redirect_uri": redirect_uri,
            });
        }
        let mut s_bytes = [0u8; 16];
        let mut v_bytes = [0u8; 48];
        rand::thread_rng().fill_bytes(&mut s_bytes);
        rand::thread_rng().fill_bytes(&mut v_bytes);
        let state = URL_SAFE_NO_PAD.encode(s_bytes);
        let verifier = URL_SAFE_NO_PAD.encode(v_bytes);
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
        let now = now_epoch();
        {
            let mut g = self
                .pending_verifiers
                .lock()
                .unwrap_or_else(|e| e.into_inner());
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

        let mut u = Url::parse("https://accounts.spotify.com/authorize").unwrap();
        u.query_pairs_mut()
            .append_pair("response_type", "code")
            .append_pair("client_id", cfg.spotify_client_id.trim())
            .append_pair("scope", SPOTIFY_SCOPES)
            .append_pair("redirect_uri", &redirect_uri)
            .append_pair("state", &state)
            .append_pair("code_challenge_method", "S256")
            .append_pair("code_challenge", &challenge);
        json!({
            "ok": true,
            "auth_url": u.to_string(),
            "redirect_uri": redirect_uri,
        })
    }

    pub async fn exchange_code(
        &self,
        http: &reqwest::Client,
        cfg_mtx: &Mutex<AetherConfig>,
        code: &str,
        state: &str,
        bound_port: u16,
    ) -> (bool, String) {
        let entry = self
            .pending_verifiers
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(state);
        let now = now_epoch();
        let Some((ver, ts)) = entry else {
            return (false, "Invalid or expired Spotify OAuth state parameter.".into());
        };
        if now - ts > 900.0 {
            return (false, "Spotify OAuth state parameter expired.".into());
        }
        let (client_id, redirect_uri) = {
            let c = cfg_mtx.lock().unwrap_or_else(|e| e.into_inner());
            (c.spotify_client_id.trim().to_string(), Self::effective_redirect_uri(&c, bound_port))
        };
        let res = http
            .post("https://accounts.spotify.com/api/token")
            .form(&[
                ("grant_type", "authorization_code"),
                ("code", code),
                ("redirect_uri", redirect_uri.as_str()),
                ("client_id", client_id.as_str()),
                ("code_verifier", ver.as_str()),
            ])
            .send()
            .await;
        match res {
            Ok(r) if r.status().is_success() => {
                let body: Value = r.json().await.unwrap_or_else(|_| json!({}));
                let atok = body["access_token"].as_str().unwrap_or("").to_string();
                let rtok = body["refresh_token"].as_str().unwrap_or("").to_string();
                let exp = body["expires_in"].as_f64().unwrap_or(3600.0);
                if atok.is_empty() {
                    return (false, "Spotify returned no access_token.".into());
                }
                let mut c = cfg_mtx.lock().unwrap_or_else(|e| e.into_inner());
                c.spotify_access_token = atok;
                if !rtok.is_empty() {
                    c.spotify_refresh_token = rtok;
                }
                c.spotify_token_expires_at = now_epoch() + exp - 60.0;
                c.save_to_disk();
                (true, "Spotify Web API connected via OAuth 2.0 PKCE!".into())
            }
            Ok(r) => (false, format!("Spotify token exchange returned HTTP {}.", r.status().as_u16())),
            Err(e) => (false, format!("Spotify token exchange error: {e}")),
        }
    }

    async fn ensure_access_token(&self, http: &reqwest::Client, cfg_mtx: &Mutex<AetherConfig>) -> Option<String> {
        let (client_id, access, refresh, exp) = {
            let c = cfg_mtx.lock().unwrap_or_else(|e| e.into_inner());
            if c.spotify_client_id.trim().is_empty() {
                return None;
            }
            (
                c.spotify_client_id.trim().to_string(),
                c.spotify_access_token.clone(),
                c.spotify_refresh_token.clone(),
                c.spotify_token_expires_at,
            )
        };
        if !access.is_empty() && now_epoch() < exp {
            return Some(access);
        }
        if refresh.is_empty() {
            return if access.is_empty() { None } else { Some(access) };
        }
        let resp = http
            .post("https://accounts.spotify.com/api/token")
            .form(&[
                ("grant_type", "refresh_token"),
                ("refresh_token", refresh.as_str()),
                ("client_id", client_id.as_str()),
            ])
            .send()
            .await
            .ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let tok: Value = resp.json().await.ok()?;
        let new_a = tok["access_token"].as_str()?.to_string();
        let new_r = tok["refresh_token"].as_str().unwrap_or("").to_string();
        let new_e = tok["expires_in"].as_f64().unwrap_or(3600.0);
        let mut c = cfg_mtx.lock().unwrap_or_else(|e| e.into_inner());
        c.spotify_access_token = new_a.clone();
        if !new_r.is_empty() {
            c.spotify_refresh_token = new_r;
        }
        c.spotify_token_expires_at = now_epoch() + new_e - 60.0;
        c.save_to_disk();
        Some(new_a)
    }

    pub async fn execute_command(
        &self,
        http: &reqwest::Client,
        cfg_mtx: &Mutex<AetherConfig>,
        command: &str,
        query: &str,
        media_type: &str,
        volume_pct: Option<i64>,
        dry_run: bool,
    ) -> (bool, String, Value) {
        let cmd = command.trim().to_lowercase();
        let mut meta = json!({"command": cmd, "query": query, "mode": "local_launcher"});
        if cmd == "launch" {
            if dry_run {
                return (true, "Dry-run: would launch local Spotify Desktop app.".into(), meta);
            }
            return match Self::launch_local_uri("spotify:") {
                Ok(m) => (true, m, meta),
                Err(e) => (false, e, meta),
            };
        }

        if let Some(token) = self.ensure_access_token(http, cfg_mtx).await {
            meta["mode"] = json!("spotify_web_api");
            match cmd.as_str() {
                "now_playing" => {
                    if let Ok(r) = http
                        .get("https://api.spotify.com/v1/me/player/currently-playing")
                        .bearer_auth(&token)
                        .send()
                        .await
                    {
                        if r.status().as_u16() == 204 {
                            return (true, "Nothing is currently playing on Spotify.".into(), meta);
                        }
                        if r.status().is_success() {
                            let v: Value = r.json().await.unwrap_or_else(|_| json!({}));
                            let title = v["item"]["name"].as_str().unwrap_or("Unknown track");
                            return (true, format!("Currently playing '{title}' on Spotify."), meta);
                        }
                    }
                }
                "pause" | "resume" | "next" | "previous" | "volume" => {
                    if dry_run {
                        return (true, format!("Dry-run: Spotify Web API '{cmd}' ready."), meta);
                    }
                    let req = match cmd.as_str() {
                        "pause" => http.put("https://api.spotify.com/v1/me/player/pause"),
                        "resume" => http.put("https://api.spotify.com/v1/me/player/play"),
                        "next" => http.post("https://api.spotify.com/v1/me/player/next"),
                        "previous" => http.post("https://api.spotify.com/v1/me/player/previous"),
                        _ => http.put(&format!(
                            "https://api.spotify.com/v1/me/player/volume?volume_percent={}",
                            volume_pct.unwrap_or(50).clamp(0, 100)
                        )),
                    };
                    if let Ok(r) = req.bearer_auth(&token).send().await {
                        if r.status().is_success() {
                            return (true, format!("Executed Spotify Web API command '{cmd}'."), meta);
                        }
                    }
                }
                "play" if !query.trim().is_empty() => {
                    let mtype = if ["track", "playlist", "album", "artist"].contains(&media_type) {
                        media_type
                    } else {
                        "track"
                    };
                    if let Ok(sr) = http
                        .get("https://api.spotify.com/v1/search")
                        .bearer_auth(&token)
                        .query(&[("q", query.trim()), ("type", mtype), ("limit", "1")])
                        .send()
                        .await
                    {
                        if sr.status().is_success() {
                            let body: Value = sr.json().await.unwrap_or_else(|_| json!({}));
                            let bucket = format!("{mtype}s");
                            if let Some(uri) = body[&bucket]["items"][0]["uri"].as_str() {
                                let title = body[&bucket]["items"][0]["name"].as_str().unwrap_or(query);
                                meta["uri"] = json!(uri);
                                if dry_run {
                                    return (true, format!("Dry-run: found '{title}' ({uri})."), meta);
                                }
                                let play_body = if mtype == "track" {
                                    json!({"uris": [uri]})
                                } else {
                                    json!({"context_uri": uri})
                                };
                                if let Ok(pr) = http
                                    .put("https://api.spotify.com/v1/me/player/play")
                                    .bearer_auth(&token)
                                    .json(&play_body)
                                    .send()
                                    .await
                                {
                                    if pr.status().is_success() {
                                        return (true, format!("Now playing '{title}' on Spotify."), meta);
                                    }
                                    if pr.status().as_u16() == 403 {
                                        let _ = Self::launch_local_uri(uri);
                                        return (true, format!("Opened '{title}' directly in Spotify Desktop."), meta);
                                    }
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }

        // Local Windows Launcher / Media Key Fallback
        match cmd.as_str() {
            "play" => {
                let cq = query.trim();
                if cq.is_empty() {
                    if dry_run {
                        return (true, "Dry-run: would toggle playback via Windows media key.".into(), meta);
                    }
                    let ok = Self::send_media_key("play_pause");
                    return (ok, "Toggled Spotify playback via Windows media controls.".into(), meta);
                }
                let encoded: String = url::form_urlencoded::byte_serialize(cq.as_bytes()).collect();
                let uri = if SAFE_SPOTIFY_URI_RE.is_match(cq) {
                    cq.to_string()
                } else {
                    format!("spotify:search:{encoded}")
                };
                meta["uri"] = json!(uri);
                if dry_run {
                    return (true, format!("Dry-run: would launch Spotify Desktop with {uri}."), meta);
                }
                match Self::launch_local_uri(&uri) {
                    Ok(_) => (true, format!("Fired up Spotify for '{cq}'."), meta),
                    Err(e) => (false, e, meta),
                }
            }
            "pause" | "resume" | "play_pause" => {
                if dry_run {
                    return (true, format!("Dry-run: would send media play/pause key for '{cmd}'."), meta);
                }
                (Self::send_media_key("play_pause"), format!("Sent media {cmd} signal to Spotify."), meta)
            }
            "next" => {
                if dry_run {
                    return (true, "Dry-run: would skip to next track.".into(), meta);
                }
                (Self::send_media_key("next"), "Skipped to next track.".into(), meta)
            }
            "previous" => {
                if dry_run {
                    return (true, "Dry-run: would jump to previous track.".into(), meta);
                }
                (Self::send_media_key("previous"), "Returned to previous track.".into(), meta)
            }
            "volume" => (false, "Exact volume control requires Spotify Web API OAuth. Connect your Spotify Client ID in Config.".into(), meta),
            "now_playing" => (false, "Now-playing readout requires Spotify Web API OAuth. Connect your Spotify Client ID in Config.".into(), meta),
            _ => (false, format!("Unknown Spotify command '{cmd}'."), meta),
        }
    }
}
