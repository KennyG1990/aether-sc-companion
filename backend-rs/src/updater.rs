//! SPEC-005: GitHub Releases SemVer Checker & Constant-Time SHA-256 Verified Staging Auto-Updater.
//!
//! Hardened against open-redirect SSRF (`redirect::Policy::none()` + per-hop allowlist check),
//! memory exhaustion (streaming chunk caps prior to buffering), non-PE payload spoofing (`MZ` header guard),
//! and unverified artifact persistence (hash verified against `.part` before atomic promote).

use crate::config::resolve_data_dir;
use chrono::Utc;
use reqwest::{redirect::Policy, Client};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

const MAX_RELEASE_JSON_BYTES: usize = 2 * 1024 * 1024;
const MAX_SHA256_MANIFEST_BYTES: usize = 64 * 1024;
const MAX_UPDATE_BYTES: usize = 100 * 1024 * 1024;
const MAX_REDIRECT_HOPS: usize = 5;

const ALLOWED_GITHUB_HOSTS: &[&str] = &[
    "api.github.com",
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
    "raw.githubusercontent.com",
];

pub const GITHUB_REPO_SLUG: &str = "KennyG1990/aether-sc-companion";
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
            "repo": GITHUB_REPO_SLUG,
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

/// Fetch bytes using explicit manual redirect following (`Policy::none()`) and bounded chunked reads.
/// Re-validates every redirect `Location` target against `is_allowed_update_url` before following.
pub async fn fetch_allowlisted_bytes(
    _shared_http: &Client,
    initial_url: &str,
    allow_loopback_test: bool,
    max_bytes: usize,
    user_agent: &str,
    accept: Option<&str>,
) -> Result<Vec<u8>, String> {
    let mut builder = Client::builder()
        .redirect(Policy::none())
        .timeout(Duration::from_secs(45));
    if allow_loopback_test {
        builder = builder.no_proxy();
    }
    let client = builder
        .build()
        .map_err(|e| format!("HTTP client build failed: {e}"))?;

    let mut current_url = initial_url.trim().to_string();
    for _hop in 0..=MAX_REDIRECT_HOPS {
        if !is_allowed_update_url(&current_url, allow_loopback_test) {
            return Err("Blocked unapproved URL outside GitHub release allowlist.".into());
        }

        let mut req = client.get(&current_url).header("User-Agent", user_agent);
        if let Some(acc) = accept {
            req = req.header("Accept", acc);
        }

        let mut resp = req
            .send()
            .await
            .map_err(|e| format!("Network request failed: {e}"))?;

        if resp.status().is_redirection() {
            let loc = resp
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|v| v.to_str().ok())
                .ok_or_else(|| "Redirect response missing Location header.".to_string())?;
            let base = url::Url::parse(&current_url)
                .map_err(|_| "Invalid base URL during redirect".to_string())?;
            let next_url = base
                .join(loc.trim())
                .map_err(|_| "Invalid redirect Location URL".to_string())?
                .to_string();
            if !is_allowed_update_url(&next_url, allow_loopback_test) {
                return Err(
                    "Blocked redirect target outside GitHub release allowlist (open-redirect SSRF prevented).".into(),
                );
            }
            current_url = next_url;
            continue;
        }

        if !resp.status().is_success() {
            return Err(format!("Remote HTTP {}", resp.status().as_u16()));
        }

        if let Some(cl) = resp.content_length() {
            if cl as usize > max_bytes {
                return Err(format!(
                    "Remote payload Content-Length ({cl} bytes) exceeds cap ({max_bytes} bytes)."
                ));
            }
        }

        let mut buf = Vec::new();
        while let Some(chunk) = resp
            .chunk()
            .await
            .map_err(|e| format!("Stream read failed: {e}"))?
        {
            if buf.len().saturating_add(chunk.len()) > max_bytes {
                return Err(format!(
                    "Streaming payload exceeded safety cap ({max_bytes} bytes)."
                ));
            }
            buf.extend_from_slice(&chunk);
        }
        return Ok(buf);
    }

    Err("Exceeded maximum redirect hops (5) while fetching release artifact.".into())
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

    let raw = match fetch_allowlisted_bytes(
        http,
        target,
        allow_loopback_test,
        MAX_RELEASE_JSON_BYTES,
        &format!("AETHER/{current_version}"),
        Some("application/vnd.github+json"),
    )
    .await
    {
        Ok(b) => b,
        Err(detail) => return json!({"ok": false, "detail": format!("Release check failed: {detail}")}),
    };

    let body: Value = match serde_json::from_slice(&raw) {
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
        "repo": GITHUB_REPO_SLUG,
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

    let sha_bytes = match fetch_allowlisted_bytes(
        http,
        sha256_url,
        allow_loopback_test,
        MAX_SHA256_MANIFEST_BYTES,
        "AETHER-Updater",
        Some("text/plain"),
    )
    .await
    {
        Ok(b) => b,
        Err(detail) => {
            return json!({
                "ok": false,
                "staged_ready": false,
                "detail": format!("Failed to fetch SHA-256 manifest: {detail}"),
            });
        }
    };

    let manifest_txt = String::from_utf8_lossy(&sha_bytes);
    let Some(expected_sha) = extract_sha256_from_manifest(&manifest_txt) else {
        return json!({
            "ok": false,
            "staged_ready": false,
            "detail": "SHA-256 manifest missing valid 64-char hex digest.",
        });
    };

    let bytes = match fetch_allowlisted_bytes(
        http,
        exe_url,
        allow_loopback_test,
        MAX_UPDATE_BYTES,
        "AETHER-Updater",
        Some("application/octet-stream"),
    )
    .await
    {
        Ok(b) => b,
        Err(detail) => {
            return json!({
                "ok": false,
                "staged_ready": false,
                "detail": format!("Binary download error: {detail}"),
            });
        }
    };

    if bytes.is_empty() || bytes.len() > MAX_UPDATE_BYTES {
        return json!({
            "ok": false,
            "staged_ready": false,
            "detail": format!("Downloaded binary size out of bounds ({} bytes).", bytes.len()),
        });
    }

    // Reject non-PE binaries before staging to disk
    if bytes.len() < 2 || &bytes[0..2] != b"MZ" {
        return json!({
            "ok": false,
            "staged_ready": false,
            "detail": "Downloaded payload rejected: missing Windows PE 'MZ' header.",
        });
    }

    if let Err(e) = fs::create_dir_all(updates_dir) {
        return json!({
            "ok": false,
            "staged_ready": false,
            "detail": format!("Failed to create updates dir: {e}"),
        });
    }

    let part_exe = updates_dir.join("AETHER.staged.exe.part");
    let staged_exe = updates_dir.join("AETHER.staged.exe");
    let _ = fs::remove_file(&staged_exe);

    if let Err(e) = fs::write(&part_exe, &bytes) {
        return json!({
            "ok": false,
            "staged_ready": false,
            "detail": format!("Failed writing temporary update part: {e}"),
        });
    }

    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    let actual_sha = format!("{:x}", hasher.finalize());

    if !constant_time_hex_eq(&expected_sha, &actual_sha) {
        let _ = fs::remove_file(&part_exe);
        let _ = fs::remove_file(&staged_exe);
        return json!({
            "ok": false,
            "staged_ready": false,
            "expected_sha256": expected_sha,
            "actual_sha256": actual_sha,
            "detail": "SHA-256 checksum mismatch — tampered payload deleted immediately.",
        });
    }

    if let Err(e) = fs::rename(&part_exe, &staged_exe) {
        let _ = fs::remove_file(&part_exe);
        return json!({
            "ok": false,
            "staged_ready": false,
            "detail": format!("Failed promoting verified staged binary: {e}"),
        });
    }

    let manifest_path = updates_dir.join("staged_update.json");
    let _ = fs::write(
        &manifest_path,
        serde_json::to_string_pretty(&json!({
            "repo": GITHUB_REPO_SLUG,
            "staged_exe": staged_exe.to_string_lossy(),
            "sha256": actual_sha,
            "size_bytes": bytes.len(),
            "verified_at": Utc::now().to_rfc3339(),
        }))
        .unwrap_or_default(),
    );

    // Zero-interpolation helper batch script: accepts optional target EXE arg (%1) or backs up sibling AETHER.exe
    let apply_cmd = updates_dir.join("apply-update.cmd");
    let cmd_body = concat!(
        "@echo off\r\n",
        "setlocal EnableExtensions\r\n",
        "set \"STAGED=%~dp0AETHER.staged.exe\"\r\n",
        "if not exist \"%STAGED%\" (\r\n",
        "  echo Verified binary not found: \"%STAGED%\"\r\n",
        "  exit /b 1\r\n",
        ")\r\n",
        "echo Waiting for running AETHER.exe to close before swap...\r\n",
        "set /a TRIES=0\r\n",
        ":waitloop\r\n",
        "tasklist /FI \"IMAGENAME eq AETHER.exe\" 2>NUL | find /I \"AETHER.exe\" >NUL\r\n",
        "if errorlevel 1 goto ready\r\n",
        "set /a TRIES+=1\r\n",
        "if %TRIES% GEQ 15 (\r\n",
        "  echo Close AETHER.exe manually and re-run this script.\r\n",
        "  exit /b 2\r\n",
        ")\r\n",
        "ping -n 2 127.0.0.1 >NUL\r\n",
        "goto waitloop\r\n",
        ":ready\r\n",
        "if \"%~1\"==\"\" (\r\n",
        "  echo Verified update staged at: \"%STAGED%\"\r\n",
        "  echo Pass your AETHER.exe path as argument to swap automatically.\r\n",
        "  exit /b 0\r\n",
        ")\r\n",
        "if exist \"%~1\" copy /Y \"%~1\" \"%~1.bak\" >NUL\r\n",
        "copy /Y \"%STAGED%\" \"%~1\" >NUL\r\n",
        "if errorlevel 1 (\r\n",
        "  echo Update copy failed.\r\n",
        "  exit /b 3\r\n",
        ")\r\n",
        "echo Updated AETHER binary cleanly. Launching...\r\n",
        "start \"\" \"%~1\"\r\n",
    );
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
