//! AETHER Security Primitives: Windows DPAPI Secret Encryption, Localhost Origin/CSRF/SSRF Guards & Rate Limiter.

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use url::Url;

pub const MAX_AUDIO_UPLOAD_BYTES: usize = 10 * 1024 * 1024;
const DPAPI_PREFIX: &str = "dpapi:";

pub fn allowed_local_origins() -> HashSet<String> {
    let mut set = HashSet::new();
    set.insert("http://localhost:5173".to_string());
    set.insert("http://127.0.0.1:5173".to_string());
    for port in 8785..8800 {
        set.insert(format!("http://localhost:{port}"));
        set.insert(format!("http://127.0.0.1:{port}"));
    }
    set
}

pub fn allowed_local_origins_for_port(bound_port: u16) -> HashSet<String> {
    if bound_port == 0 {
        return allowed_local_origins();
    }
    let mut set = HashSet::new();
    set.insert("http://localhost:5173".to_string());
    set.insert("http://127.0.0.1:5173".to_string());
    set.insert(format!("http://localhost:{bound_port}"));
    set.insert(format!("http://127.0.0.1:{bound_port}"));
    set.insert(format!("http://[::1]:{bound_port}"));
    set
}

pub fn is_allowed_browser_origin(origin: Option<&str>) -> bool {
    is_allowed_browser_origin_for_port(origin, 0)
}

pub fn is_allowed_browser_origin_for_port(origin: Option<&str>, bound_port: u16) -> bool {
    let Some(raw) = origin else {
        return true;
    };
    let clean = raw.trim().trim_end_matches('/').to_lowercase();
    if clean.is_empty() {
        return true;
    }
    allowed_local_origins_for_port(bound_port).contains(&clean)
}

pub fn is_allowed_host_header(host: Option<&str>, bound_port: u16) -> bool {
    let Some(raw) = host else {
        return false;
    };
    let h = raw.trim().to_lowercase();
    if h.is_empty() {
        return false;
    }
    if bound_port > 0 {
        return h == format!("127.0.0.1:{bound_port}")
            || h == format!("localhost:{bound_port}")
            || h == format!("[::1]:{bound_port}")
            || h == "127.0.0.1:5173"
            || h == "localhost:5173"
            || (bound_port == 80 && (h == "127.0.0.1" || h == "localhost" || h == "[::1]"));
    }
    if matches!(h.as_str(), "127.0.0.1" | "localhost" | "[::1]") {
        return true;
    }
    for prefix in ["127.0.0.1:", "localhost:", "[::1]:"] {
        if let Some(port_part) = h.strip_prefix(prefix) {
            return !port_part.is_empty() && port_part.parse::<u16>().is_ok();
        }
    }
    false
}

pub fn escape_html(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for c in raw.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#x27;"),
            _ => out.push(c),
        }
    }
    out
}

pub fn is_valid_voice_id(vid: &str) -> bool {
    !vid.is_empty()
        && vid.len() <= 64
        && vid
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

pub fn is_loopback_endpoint(url_or_target: &str) -> bool {
    let trimmed = url_or_target.trim();
    if trimmed.is_empty() {
        return false;
    }
    let normalized = if trimmed.contains("://") {
        trimmed.to_string()
    } else {
        format!("http://{trimmed}")
    };
    let Ok(parsed) = Url::parse(&normalized) else {
        return false;
    };
    if !matches!(parsed.scheme(), "http" | "https" | "ws" | "wss") {
        return false;
    }
    let Some(host) = parsed.host_str() else {
        return false;
    };
    let host_low = host.trim_matches(|c| c == '[' || c == ']').to_lowercase();
    matches!(host_low.as_str(), "127.0.0.1" | "localhost" | "::1")
}

pub fn is_valid_relay_url(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return false;
    }
    if matches!(trimmed.to_ascii_lowercase().as_str(), "internet_free" | "auto") {
        return true;
    }
    let trimmed = trimmed.strip_prefix("mqtt+").unwrap_or(trimmed);
    let normalized = if let Some(rest) = trimmed.strip_prefix("http://") {
        format!("ws://{rest}")
    } else if let Some(rest) = trimmed.strip_prefix("https://") {
        format!("wss://{rest}")
    } else {
        trimmed.to_string()
    };
    let Ok(parsed) = Url::parse(&normalized) else {
        return false;
    };
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return false;
    }
    let scheme = parsed.scheme();
    if !matches!(scheme, "ws" | "wss") {
        return false;
    }
    let Some(host) = parsed.host_str() else {
        return false;
    };
    let h = host.trim_matches(|c| c == '[' || c == ']').to_lowercase();
    if h.is_empty()
        || matches!(
            h.as_str(),
            "169.254.169.254" | "metadata.google.internal" | "metadata.azure.com" | "100.100.100.200" | "0.0.0.0" | "::"
        )
        || h.starts_with("fe80:")
    {
        return false;
    }
    let is_local_or_vpn = if matches!(h.as_str(), "127.0.0.1" | "localhost" | "::1") {
        true
    } else if let Ok(ip) = h.parse::<std::net::Ipv4Addr>() {
        let o = ip.octets();
        if (o[0] == 169 && o[1] == 254) || o[0] >= 224 || o[0] == 0 {
            return false;
        }
        ip.is_loopback()
            || ip.is_private()
            || (o[0] == 100 && (64..=127).contains(&o[1]))
    } else {
        false
    };
    if scheme == "ws" && !is_local_or_vpn {
        return false;
    }
    true
}

#[cfg(windows)]
pub fn dpapi_encrypt_secret_strict(plaintext: &str) -> Result<String, String> {
    use std::ptr;
    use windows_sys::Win32::Security::Cryptography::{
        CryptProtectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };
    use windows_sys::Win32::Foundation::LocalFree;

    if plaintext.is_empty() {
        return Ok(String::new());
    }
    if plaintext.starts_with(DPAPI_PREFIX) {
        return Ok(plaintext.to_string());
    }

    let mut raw = plaintext.as_bytes().to_vec();
    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: raw.len() as u32,
        pbData: raw.as_mut_ptr(),
    };
    let mut out_blob = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: ptr::null_mut(),
    };
    let desc: Vec<u16> = "AETHER Secret\0".encode_utf16().collect();

    let ok = unsafe {
        CryptProtectData(
            &in_blob,
            desc.as_ptr(),
            ptr::null(),
            ptr::null(),
            ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
    };
    raw.fill(0);
    if ok == 0 || out_blob.pbData.is_null() {
        return Err("Windows DPAPI encryption failed; refusing plaintext secret storage.".to_string());
    }
    let cipher = unsafe {
        let slice = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize);
        let encoded = format!("{DPAPI_PREFIX}{}", B64.encode(slice));
        LocalFree(out_blob.pbData as _);
        encoded
    };
    Ok(cipher)
}

#[cfg(not(windows))]
pub fn dpapi_encrypt_secret_strict(plaintext: &str) -> Result<String, String> {
    Ok(plaintext.to_string())
}

pub fn dpapi_encrypt_secret(plaintext: &str) -> String {
    dpapi_encrypt_secret_strict(plaintext).unwrap_or_default()
}

#[cfg(windows)]
pub fn dpapi_decrypt_secret(stored: &str) -> String {
    use std::ptr;
    use windows_sys::Win32::Security::Cryptography::{
        CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };
    use windows_sys::Win32::Foundation::LocalFree;

    if stored.is_empty() {
        return String::new();
    }
    let Some(b64_part) = stored.strip_prefix(DPAPI_PREFIX) else {
        return stored.to_string();
    };
    let Ok(mut cipher) = B64.decode(b64_part) else {
        return String::new();
    };
    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: cipher.len() as u32,
        pbData: cipher.as_mut_ptr(),
    };
    let mut out_blob = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: ptr::null_mut(),
    };
    let ok = unsafe {
        CryptUnprotectData(
            &in_blob,
            ptr::null_mut(),
            ptr::null(),
            ptr::null(),
            ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
    };
    if ok == 0 || out_blob.pbData.is_null() {
        return String::new();
    }
    unsafe {
        let slice = std::slice::from_raw_parts_mut(out_blob.pbData, out_blob.cbData as usize);
        let out = String::from_utf8(slice.to_vec()).unwrap_or_default();
        slice.fill(0);
        LocalFree(out_blob.pbData as _);
        out
    }
}

#[cfg(not(windows))]
pub fn dpapi_decrypt_secret(stored: &str) -> String {
    if stored.starts_with(DPAPI_PREFIX) {
        String::new()
    } else {
        stored.to_string()
    }
}

pub struct SlidingWindowRateLimiter {
    max_calls: usize,
    window: Duration,
    buckets: Mutex<HashMap<String, VecDeque<Instant>>>,
}

impl SlidingWindowRateLimiter {
    pub fn new(max_calls: usize, window_sec: u64) -> Self {
        Self {
            max_calls,
            window: Duration::from_secs(window_sec),
            buckets: Mutex::new(HashMap::new()),
        }
    }

    pub fn allow(&self, bucket: &str) -> bool {
        let now = Instant::now();
        let mut guard = self.buckets.lock().unwrap_or_else(|e| e.into_inner());
        let q = guard.entry(bucket.to_string()).or_default();
        while let Some(&front) = q.front() {
            if now.duration_since(front) >= self.window {
                q.pop_front();
            } else {
                break;
            }
        }
        if q.len() >= self.max_calls {
            return false;
        }
        q.push_back(now);
        true
    }
}
