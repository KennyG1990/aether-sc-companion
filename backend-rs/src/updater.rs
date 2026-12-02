//! SPEC-005: GitHub Releases SemVer Checker & Constant-Time SHA-256 Verified Staging Auto-Updater.

use crate::config::resolve_data_dir;
use chrono::Utc;
use reqwest::Client;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const MAX_UPDATE_BYTES: usize = 100 * 1024 * 1024;
const ALLOWED_GITHUB_HOSTS: &[&str] = &[
    "api.github.com",
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
    "raw.githubusercontent.com",
];

pub const DEFAULT_RELEASE_API_URL: &str =
    "https://api.github.com/repos/KennyG1990/aether-sc-companion/releases/latest";

#[derive(Default)]
pub struct UpdaterState {
    pub inner: Mutex<UpdaterInner>,
}

#[derive(Clone, Debug, Default)]
pub struct UpdaterInner {
    pub last_checked_at: Option<String>,
    pub update_available: bool,
    pub latest_version: String,
    pub release_url: String,
    pub exe_download_url: String,
    pub exe_size_bytes: u64,
    pub sha256_url: String,
    pub notes_preview: String,
    pub staged_ready: bool,
    pub staged_exe_path: String,
    pub staged_sha256: String,
    pub apply_cmd_path: String,
    pub detail: String,
}

impl UpdaterState {
    pub fn status_json(&self, current_version: &str, auto_check_enabled: bool) -> Value {
        let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        json!({
            "current_version": current_version,
            "auto_update_check_enabled": auto_check_enabled,
            "last_checked_at": g.last_checked_at,
            "update_available": g.update_available,
            "latest_version": g.latest_version,
            "release_url": g.release_url,
            "exe_download_url": g.exe_download_url,
            "exe_size_bytes": g.exe_size_bytes,
            "sha256_url": g.sha256_url,
            "notes_preview": g.notes_preview,
            "staged_ready": g.staged_ready,
            "staged_exe_path": g.staged_exe_path,
            "staged_sha256": g.staged_sha256,
            "apply_cmd_path": g.apply_cmd_path,
            "detail": if g.detail.is_empty() { "No update check run yet." } else { g.detail.as_str() },
        })
    }
}

pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let clean = raw
        .trim()
        .trim_start_matches('v')
        .trim_start_matches('V')
        .split(['-', '+'])
        .next()
        .unwrap_or("");
    let mut parts = clean.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    match (parse_semver(current), parse_semver(candidate)) {
        (Some(cur), Some(cand)) => cand > cur,
        _ => false,
    }
}

pub fn is_allowed_update_url(raw: &str, allow_loopback_test: bool) -> bool {
    let Ok(parsed) = url::Url::parse(raw.trim()) else {
        return false;
    };
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return false;
    }
    let Some(host) = parsed.host_str() else {
        return false;
    };
    let host_low = host.to_lowercase();
    if parsed.scheme() == "https" && ALLOWED_GITHUB_HOSTS.contains(&host_low.as_str()) {
        return true;
    }
    allow_loopback_test
        && parsed.scheme() == "http"
        && (host_low == "127.0.0.1" || host_low == "localhost")
}

pub fn constant_time_hex_eq(a: &str, b: &str) -> bool {
    let a_low = a.trim().to_ascii_lowercase();
    let b_low = b.trim().to_ascii_lowercase();
    if a_low.len() != 64 || b_low.len() != 64 {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a_low.as_bytes().iter().zip(b_low.as_bytes().iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

pub fn extract_sha256_from_manifest(raw: &str) -> Option<String> {
    for tok in raw.split_whitespace() {
        let trimmed = tok.trim();
        if trimmed.len() == 64 && trimmed.chars().all(|c| c.is_ascii_hexdigit()) {
            return Some(trimmed.to_ascii_lowercase());
        }
    }
    None
}

pub async fn check_latest_release(
    http: &Client,
    current_version: &str,
    feed_url: Option<&str>,
    allow_loopback_test: bool,
) -> Value {
    let target = feed_url.unwrap_or(DEFAULT_RELEASE_API_URL).trim();
    if !is_allowed_update_url(target, allow_loopback_test) {
        return json!({"ok": false, "detail": "Blocked non-GitHub update feed URL."});
    }

    let resp = match http
        .get(target)
        .header("User-Agent", format!("AETHER/{current_version}"))
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
    {
        Ok(r) => r,
        Err(e) => {
            return json!({"ok": false, "detail": format!("Update check network error: {e}")});
        }
    };

    if !resp.status().is_success() {
        return json!({"ok": false, "detail": format!("GitHub Releases HTTP {}", resp.status().as_u16())});
    }

    let body: Value = match resp.json().await {
        Ok(v) => v,
        Err(e) => return json!({"ok": false, "detail": format!("Invalid release JSON: {e}")}),
    };

    let tag = body["tag_name"].as_str().unwrap_or("").trim().to_string();
    let release_url = body["html_url"].as_str().unwrap_or("").trim().to_string();
    let notes_preview: String = body["body"]
        .as_str()
        .unwrap_or("")
        .chars()
        .take(360)
        .collect();

    let mut exe_url = String::new();
    let mut exe_size = 0u64;
    let mut sha_url = String::new();
    if let Some(assets) = body["assets"].as_array() {
        for a in assets {
            let name = a["name"].as_str().unwrap_or("");
            let dl = a["browser_download_url"].as_str().unwrap_or("");
            if name.eq_ignore_ascii_case("AETHER.exe") {
                exe_url = dl.to_string();
                exe_size = a["size"].as_u64().unwrap_or(0);
            } else if name.eq_ignore_ascii_case("AETHER.exe.sha256") {
                sha_url = dl.to_string();
            }
        }
    }

    let latest_clean = tag.trim_start_matches(['v', 'V']).to_string();
    let update_available = is_newer_version(current_version, &latest_clean);
    let checked_at = Utc::now().to_rfc3339();
    let detail = if update_available {
        format!("Update v{latest_clean} available (current v{current_version}).")
    } else {
        format!("AETHER v{current_version} is up to date.")
    };

    json!({
        "ok": true,
        "last_checked_at": checked_at,
        "current_version": current_version,
        "latest_version": latest_clean,
        "update_available": update_available,
        "release_url": release_url,
        "exe_download_url": exe_url,
        "exe_size_bytes": exe_size,
        "sha256_url": sha_url,
        "notes_preview": notes_preview,
        "detail": detail,
    })
}

pub async fn stage_verified_update(
    http: &Client,
    exe_url: &str,
    sha256_url: &str,
    updates_dir: &Path,
    allow_loopback_test: bool,
) -> Value {
    if !is_allowed_update_url(exe_url, allow_loopback_test)
        || !is_allowed_update_url(sha256_url, allow_loopback_test)
    {
        return json!({
            "ok": false,
            "staged_ready": false,
            "detail": "Blocked unapproved download URL outside GitHub release allowlist.",
        });
    }

    let sha_resp = match http
        .get(sha256_url)
        .header("User-Agent", "AETHER-Updater")
        .send()
        .await
    {
        Ok(r) if r.status().is_success() => r,
        Ok(r) => {
            return json!({
                "ok": false,
                "staged_ready": false,
                "detail": format!("Failed to fetch SHA-256 manifest (HTTP {}).", r.status().as_u16()),
            });
        }
        Err(e) => {
            return json!({
                "ok": false,
                "staged_ready": false,
                "detail": format!("SHA-256 manifest fetch error: {e}"),
            });
        }
    };

    let manifest_txt = sha_resp.text().await.unwrap_or_default();
    let Some(expected_sha) = extract_sha256_from_manifest(&manifest_txt) else {
        return json!({
            "ok": false,
            "staged_ready": false,
            "detail": "SHA-256 manifest missing valid 64-char hex digest.",
        });
    };

    let exe_resp = match http
        .get(exe_url)
        .header("User-Agent", "AETHER-Updater")
        .send()
        .await
    {
        Ok(r) if r.status().is_success() => r,
        Ok(r) => {
            return json!({
                "ok": false,
                "staged_ready": false,
                "detail": format!("Failed to fetch release binary (HTTP {}).", r.status().as_u16()),
            });
        }
        Err(e) => {
            return json!({
                "ok": false,
                "staged_ready": false,
                "detail": format!("Binary download error: {e}"),
            });
        }
    };

    let bytes = match exe_resp.bytes().await {
        Ok(b) => b,
        Err(e) => {
            return json!({"ok": false, "staged_ready": false, "detail": format!("Read failed: {e}")});
        }
    };
    if bytes.is_empty() || bytes.len() > MAX_UPDATE_BYTES {
        return json!({
            "ok": false,
            "staged_ready": false,
            "detail": format!("Downloaded binary size out of bounds ({} bytes).", bytes.len()),
        });
    }

    if let Err(e) = fs::create_dir_all(updates_dir) {
        return json!({"ok": false, "staged_ready": false, "detail": format!("Failed to create updates dir: {e}")});
    }
    let staged_exe = updates_dir.join("AETHER.staged.exe");
    let _ = fs::write(&staged_exe, &bytes);

    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    let actual_sha = format!("{:x}", hasher.finalize());

    if !constant_time_hex_eq(&expected_sha, &actual_sha) {
        let _ = fs::remove_file(&staged_exe);
        return json!({
            "ok": false,
            "staged_ready": false,
            "expected_sha256": expected_sha,
            "actual_sha256": actual_sha,
            "detail": "SHA-256 checksum mismatch — tampered binary deleted immediately.",
        });
    }

    let manifest_path = updates_dir.join("staged_update.json");
    let _ = fs::write(
        &manifest_path,
        serde_json::to_string_pretty(&json!({
            "staged_exe": staged_exe.to_string_lossy(),
            "sha256": actual_sha,
            "size_bytes": bytes.len(),
            "verified_at": Utc::now().to_rfc3339(),
        }))
        .unwrap_or_default(),
    );

    // Zero-interpolation helper batch file using relative folder filenames
    let apply_cmd = updates_dir.join("apply-update.cmd");
    let cmd_body = "@echo off\r\nsetlocal\r\necho Close AETHER before applying update.\r\npause\r\nif not exist \"%~dp0AETHER.staged.exe\" exit /b 1\r\necho Verified staged binary ready: \"%~dp0AETHER.staged.exe\"\r\n";
    let _ = fs::write(&apply_cmd, cmd_body);

    json!({
        "ok": true,
        "staged_ready": true,
        "staged_exe_path": staged_exe.to_string_lossy().to_string(),
        "staged_sha256": actual_sha,
        "apply_cmd_path": apply_cmd.to_string_lossy().to_string(),
        "size_bytes": bytes.len(),
        "detail": "Verified binary staged cleanly with matching SHA-256.",
    })
}

pub fn default_updates_dir() -> PathBuf {
    resolve_data_dir().join("updates")
}
