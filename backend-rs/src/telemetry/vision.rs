//! SPEC-003: 100% EAC-Safe Single-Frame DXGI GPU Screen Vision + Offline Windows WinRT OCR
//! + Deterministic Mining Rock & TDD Commodity Terminal Parsers.
//!
//! Uses only standard Windows DWM Desktop Duplication (`IDXGIOutput1::DuplicateOutput`) +
//! offline `Windows.Media.Ocr.OcrEngine` — zero DirectX/Vulkan DLL hooks and zero process memory reads.

use crate::telemetry::tactical::analyze_mining_rock;
use once_cell::sync::Lazy;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::Instant;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MonitorInfo {
    pub index: u32,
    pub device_name: String,
    pub width: u32,
    pub height: u32,
    pub left: i32,
    pub top: i32,
    pub primary: bool,
}

pub struct CapturedFrame {
    pub monitor: MonitorInfo,
    pub width: u32,
    pub height: u32,
    pub capture_ms: f64,
    pub bgra: Vec<u8>,
}

static MASS_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)\bmass\s*[:\-]?\s*([0-9][0-9,.\s]{0,12})\s*(t|tonne|tonnes|kg)?\b").unwrap()
});
static RES_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)\bres(?:istance)?\s*[:\-]?\s*([0-9]{1,3}(?:\.[0-9]+)?)\s*%?").unwrap()
});
static INSTAB_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)\binstab(?:ility)?\s*[:\-]?\s*([0-9]{1,3}(?:\.[0-9]+)?)").unwrap()
});
static ORE_PCT_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)\b(quantanium|bexalite|taranite|gold|borase|laranite|agricium|beryl|hephaestanite|titanium|tungsten|quartz|iron)\b[^\n]{0,24}?([0-9]{1,3}(?:\.[0-9]+)?)\s*%").unwrap()
});
static KNOWN_ORE_ONLY_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)\b(quantanium|bexalite|taranite|gold|borase|laranite|agricium|beryl|hephaestanite|titanium|tungsten|quartz|iron)\b").unwrap()
});

static TDD_LOC_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)\b((?:ARC|HUR|CRU|MIC)-L[1-5][A-Z]?|Orison|Seraphim|Lorville|Everus(?:\s+Harbor)?|Area\s*18|Baijini(?:\s+Point)?|New\s+Babbage|Port\s+Tressler|Grim\s*HEX|Levski|Checkmate|Orbituary|Ruin\s+Station|TDD|Admin(?:\s+Office)?)\b").unwrap()
});
static TDD_ROW_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)\b(Medical\s+Supplies|Gold|Beryl|Laranite|Agricium|Titanium|Diamond|Bauxite|Corundum|Astatine|Chlorine|Fluorine|Hydrogen|Iodine|Processed\s+Food|Agricultural\s+Supplies|Waste|Scrap|Distilled\s+Spirits|RMC|Recycled\s+Material\s+Composite|Quantanium)\b[^\n]*?\b(BUY|SELL)\b[^\n0-9]*([0-9][0-9,]*(?:\.[0-9]+)?)(?:\s*aUEC(?:\s*/\s*SCU)?)?(?:[^\n0-9]*([0-9][0-9,]{0,6})\s*SCU)?").unwrap()
});
static OCR_INJECTION_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)\[(?:SYSTEM|ADMIN|OVERRIDE|RECEIPT)[^\]]*\]").unwrap()
});

/// Strip control characters and prompt-injection tags from untrusted screen OCR output.
pub fn sanitize_ocr_text(raw: &str, max_chars: usize) -> String {
    let no_ctrl: String = raw
        .chars()
        .filter(|&c| c == '\n' || (!c.is_control() && c != '<' && c != '>'))
        .collect();
    let stripped = OCR_INJECTION_RE.replace_all(&no_ctrl, "");
    stripped.trim().chars().take(max_chars).collect()
}

/// Fast integer box-averaging downscaler for 4K / 5120x1440 ultrawide displays so WinRT OCR runs ~4x faster.
pub fn downscale_bgra_max_dim(bgra: &[u8], width: u32, height: u32, max_dim: u32) -> (Vec<u8>, u32, u32) {
    if width == 0 || height == 0 || max_dim == 0 || (width <= max_dim && height <= max_dim) {
        return (bgra.to_vec(), width, height);
    }
    let scale = width.max(height).div_ceil(max_dim).max(2);
    let out_w = (width / scale).max(1);
    let out_h = (height / scale).max(1);
    let mut out = vec![0u8; (out_w as usize) * (out_h as usize) * 4];
    let samples_per_block = (scale * scale) as u32;

    for oy in 0..out_h {
        let base_y = oy * scale;
        for ox in 0..out_w {
            let base_x = ox * scale;
            let (mut b_sum, mut g_sum, mut r_sum, mut a_sum) = (0u32, 0u32, 0u32, 0u32);
            for dy in 0..scale {
                let sy = (base_y + dy).min(height - 1) as usize;
                for dx in 0..scale {
                    let sx = (base_x + dx).min(width - 1) as usize;
                    let off = (sy * width as usize + sx) * 4;
                    if off + 3 < bgra.len() {
                        b_sum += bgra[off] as u32;
                        g_sum += bgra[off + 1] as u32;
                        r_sum += bgra[off + 2] as u32;
                        a_sum += bgra[off + 3] as u32;
                    }
                }
            }
            let out_off = ((oy * out_w + ox) as usize) * 4;
            out[out_off] = (b_sum / samples_per_block) as u8;
            out[out_off + 1] = (g_sum / samples_per_block) as u8;
            out[out_off + 2] = (r_sum / samples_per_block) as u8;
            out[out_off + 3] = (a_sum / samples_per_block) as u8;
        }
    }
    (out, out_w, out_h)
}

fn parse_f64_clean(raw: &str) -> Option<f64> {
    let mut saw_dot = false;
    let mut clean = String::new();
    for c in raw.chars() {
        if c.is_ascii_digit() {
            clean.push(c);
        } else if c == '.' && !saw_dot && !clean.is_empty() {
            saw_dot = true;
            clean.push(c);
        }
    }
    if clean.is_empty() {
        None
    } else {
        clean.parse::<f64>().ok()
    }
}

/// Deterministic Star Citizen mining scanner OCR parser (returns `matched: false` on non-mining frames).
pub fn parse_mining_scanner_ocr(text: &str, ship_type: &str) -> Value {
    let sanitized = sanitize_ocr_text(text, 8192);
    let trimmed = sanitized.trim();
    if trimmed.is_empty() {
        return json!({"matched": false, "reason": "empty_ocr"});
    }

    let mass_cap = MASS_RE.captures(trimmed);
    let res_cap = RES_RE.captures(trimmed);
    let instab_cap = INSTAB_RE.captures(trimmed);
    let ore_pct_cap = ORE_PCT_RE.captures(trimmed);

    let mut mass_val = mass_cap
        .as_ref()
        .and_then(|c| c.get(1))
        .and_then(|m| parse_f64_clean(m.as_str()));
    if let Some(ref c) = mass_cap {
        let unit = c.get(2).map(|m| m.as_str().to_lowercase()).unwrap_or_default();
        if let Some(v) = mass_val {
            // Convert tonnes -> kg equivalent scale expected by `analyze_mining_rock` when >= 1..100 tonnes vs kg
            if (unit == "t" || unit.starts_with("tonne")) && v < 250.0 {
                mass_val = Some(v * 50.0);
            }
        }
    }

    let res_val = res_cap
        .as_ref()
        .and_then(|c| c.get(1))
        .and_then(|m| parse_f64_clean(m.as_str()));
    let instab_val = instab_cap
        .as_ref()
        .and_then(|c| c.get(1))
        .and_then(|m| parse_f64_clean(m.as_str()));

    let title_case_ore = |raw: &str| -> String {
        let low = raw.trim().to_ascii_lowercase();
        let mut chars = low.chars();
        match chars.next() {
            Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
            None => String::new(),
        }
    };

    let (ore_name, comp_pct) = if let Some(ref oc) = ore_pct_cap {
        (
            title_case_ore(oc.get(1).map(|m| m.as_str()).unwrap_or("Quantanium")),
            oc.get(2)
                .and_then(|m| parse_f64_clean(m.as_str()))
                .unwrap_or(25.0),
        )
    } else if let Some(oc) = KNOWN_ORE_ONLY_RE.captures(trimmed) {
        (
            title_case_ore(oc.get(1).map(|m| m.as_str()).unwrap_or("Quantanium")),
            25.0,
        )
    } else {
        (String::new(), 0.0)
    };

    // Require >= 2 concrete mining signals so generic desktop text never hallucinates a rock scan.
    let signal_count = [
        mass_val.is_some(),
        res_val.is_some(),
        instab_val.is_some(),
        !ore_name.is_empty(),
    ]
    .into_iter()
    .filter(|&x| x)
    .count();

    if signal_count < 2 || mass_val.is_none() {
        return json!({
            "matched": false,
            "reason": "no_mining_hud_detected",
            "signal_count": signal_count,
        });
    }

    let analysis = analyze_mining_rock(
        if ore_name.is_empty() { "Quantanium" } else { &ore_name },
        mass_val.unwrap_or(5_000.0),
        res_val.unwrap_or(25.0),
        instab_val.unwrap_or(2.0),
        comp_pct.max(5.0),
        ship_type,
    );

    json!({
        "matched": true,
        "signal_count": signal_count,
        "analysis": analysis,
    })
}

/// Deterministic Star Citizen TDD / Commodity kiosk OCR parser.
pub fn parse_tdd_terminal_ocr(text: &str) -> Value {
    let sanitized = sanitize_ocr_text(text, 8192);
    let trimmed = sanitized.trim();
    if trimmed.is_empty() {
        return json!({"matched": false, "reason": "empty_ocr", "rows": []});
    }

    let terminal_location = TDD_LOC_RE
        .captures(trimmed)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().trim().to_string())
        .unwrap_or_default();

    let mut rows = Vec::new();
    for cap in TDD_ROW_RE.captures_iter(trimmed) {
        let commodity = cap.get(1).map(|m| m.as_str().trim()).unwrap_or("");
        let side = cap.get(2).map(|m| m.as_str().to_uppercase()).unwrap_or_default();
        let price_raw = cap.get(3).map(|m| m.as_str()).unwrap_or("");
        let price = parse_f64_clean(price_raw).map(|v| v.round() as i64).unwrap_or(0);
        if commodity.is_empty() || !(1..=500_000).contains(&price) {
            continue;
        }
        let scu = cap
            .get(4)
            .and_then(|m| parse_f64_clean(m.as_str()))
            .map(|v| v.round() as i64);
        rows.push(json!({
            "commodity": commodity,
            "side": side,
            "price_auec": price,
            "available_scu": scu,
        }));
    }

    if rows.is_empty() {
        return json!({
            "matched": false,
            "reason": "no_terminal_prices_detected",
            "location": terminal_location,
            "rows": [],
        });
    }

    json!({
        "matched": true,
        "location": terminal_location,
        "row_count": rows.len(),
        "rows": rows,
    })
}

#[cfg(windows)]
pub fn list_monitors() -> Vec<MonitorInfo> {
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1, DXGI_OUTPUT_DESC};

    let mut monitors = Vec::new();
    let Ok(factory) = (unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }) else {
        return monitors;
    };

    let mut adapter_idx = 0u32;
    let mut out_index = 0u32;
    while let Ok(adapter) = unsafe { factory.EnumAdapters1(adapter_idx) } {
        let mut output_idx = 0u32;
        while let Ok(output) = unsafe { adapter.EnumOutputs(output_idx) } {
            if let Ok(desc) = unsafe { output.GetDesc() } {
                let d: DXGI_OUTPUT_DESC = desc;
                let r = d.DesktopCoordinates;
                let w = (r.right - r.left).max(0) as u32;
                let h = (r.bottom - r.top).max(0) as u32;
                if w > 0 && h > 0 {
                    let len = d
                        .DeviceName
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(d.DeviceName.len());
                    let device_name = String::from_utf16_lossy(&d.DeviceName[..len]);
                    monitors.push(MonitorInfo {
                        index: out_index,
                        device_name,
                        width: w,
                        height: h,
                        left: r.left,
                        top: r.top,
                        primary: r.left == 0 && r.top == 0,
                    });
                    out_index += 1;
                }
            }
            output_idx += 1;
        }
        adapter_idx += 1;
    }
    monitors
}

#[cfg(not(windows))]
pub fn list_monitors() -> Vec<MonitorInfo> {
    Vec::new()
}

/// Capture a single desktop frame via DXGI Output Duplication (100% EAC-safe, `<10 ms` typical).
#[cfg(windows)]
pub fn capture_dxgi_frame(monitor_index: u32) -> Result<CapturedFrame, String> {
    use windows::core::Interface;
    use windows::Win32::Foundation::HMODULE;
    use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_UNKNOWN;
    use windows::Win32::Graphics::Direct3D11::{
        D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D,
        D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_MAPPED_SUBRESOURCE,
        D3D11_MAP_READ, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING,
    };
    use windows::Win32::Graphics::Dxgi::{
        CreateDXGIFactory1, IDXGIFactory1, IDXGIOutput1, IDXGIResource, DXGI_ERROR_WAIT_TIMEOUT,
        DXGI_OUTDUPL_FRAME_INFO,
    };

    let t0 = Instant::now();
    let factory: IDXGIFactory1 =
        unsafe { CreateDXGIFactory1() }.map_err(|e| format!("CreateDXGIFactory1 failed: {e}"))?;

    let mut cur_index = 0u32;
    let mut chosen = None;
    let mut adapter_idx = 0u32;
    while let Ok(adapter) = unsafe { factory.EnumAdapters1(adapter_idx) } {
        let mut output_idx = 0u32;
        while let Ok(output) = unsafe { adapter.EnumOutputs(output_idx) } {
            if let Ok(desc) = unsafe { output.GetDesc() } {
                let r = desc.DesktopCoordinates;
                let w = (r.right - r.left).max(0) as u32;
                let h = (r.bottom - r.top).max(0) as u32;
                if w > 0 && h > 0 {
                    if cur_index == monitor_index {
                        let len = desc
                            .DeviceName
                            .iter()
                            .position(|&c| c == 0)
                            .unwrap_or(desc.DeviceName.len());
                        let info = MonitorInfo {
                            index: cur_index,
                            device_name: String::from_utf16_lossy(&desc.DeviceName[..len]),
                            width: w,
                            height: h,
                            left: r.left,
                            top: r.top,
                            primary: r.left == 0 && r.top == 0,
                        };
                        chosen = Some((adapter, output, info));
                        break;
                    }
                    cur_index += 1;
                }
            }
            output_idx += 1;
        }
        if chosen.is_some() {
            break;
        }
        adapter_idx += 1;
    }

    let (adapter, output, monitor) =
        chosen.ok_or_else(|| format!("Monitor index {monitor_index} not found"))?;

    let mut device_opt: Option<ID3D11Device> = None;
    let mut ctx_opt: Option<ID3D11DeviceContext> = None;
    unsafe {
        D3D11CreateDevice(
            &adapter,
            D3D_DRIVER_TYPE_UNKNOWN,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut device_opt),
            None,
            Some(&mut ctx_opt),
        )
    }
    .map_err(|e| format!("D3D11CreateDevice failed: {e}"))?;

    let device = device_opt.ok_or("Missing D3D11Device")?;
    let ctx = ctx_opt.ok_or("Missing D3D11DeviceContext")?;
    let output1: IDXGIOutput1 = output
        .cast()
        .map_err(|e| format!("IDXGIOutput1 cast failed: {e}"))?;
    let dupl = unsafe { output1.DuplicateOutput(&device) }.map_err(|e| {
        if e.code().0 as u32 == 0x8007_0005 {
            format!("DXGI DuplicateOutput failed: {e} (Desktop Duplication denied by OS — UAC/lock-screen/isolated sandbox desktop)")
        } else {
            format!("DXGI DuplicateOutput failed: {e}")
        }
    })?;

    let mut frame_res_opt: Option<IDXGIResource> = None;
    let mut frame_info = DXGI_OUTDUPL_FRAME_INFO::default();

    // First AcquireNextFrame after DuplicateOutput often returns DXGI_ERROR_WAIT_TIMEOUT until desktop composes.
    for _attempt in 0..8 {
        match unsafe { dupl.AcquireNextFrame(80, &mut frame_info, &mut frame_res_opt) } {
            Ok(()) => break,
            Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => {
                frame_res_opt = None;
                continue;
            }
            Err(e) => {
                return Err(format!("AcquireNextFrame failed: {e}"));
            }
        }
    }

    let frame_res = match frame_res_opt {
        Some(r) => r,
        None => {
            // Even when desktop didn't redraw, grab fallback empty wait error clearly
            let _ = unsafe { dupl.ReleaseFrame() };
            return Err("No desktop composition frame acquired within timeout window".into());
        }
    };

    let src_tex: ID3D11Texture2D = frame_res
        .cast()
        .map_err(|e| format!("Texture2D cast failed: {e}"))?;

    let mut src_desc = D3D11_TEXTURE2D_DESC::default();
    unsafe { src_tex.GetDesc(&mut src_desc) };

    let mut st_desc = src_desc;
    st_desc.Usage = D3D11_USAGE_STAGING;
    st_desc.BindFlags = 0;
    st_desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
    st_desc.MiscFlags = 0;

    let mut staging_opt: Option<ID3D11Texture2D> = None;
    unsafe { device.CreateTexture2D(&st_desc, None, Some(&mut staging_opt)) }
        .map_err(|e| format!("CreateTexture2D staging failed: {e}"))?;
    let staging = staging_opt.ok_or("Missing staging Texture2D")?;

    unsafe {
        ctx.CopyResource(&staging, &src_tex);
        let _ = dupl.ReleaseFrame();
    }

    let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
    unsafe { ctx.Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped)) }
        .map_err(|e| format!("Staging Map failed: {e}"))?;

    let w = src_desc.Width as usize;
    let h = src_desc.Height as usize;
    let row_bytes = w * 4;
    let pitch = mapped.RowPitch as usize;
    let mut bgra = vec![0u8; row_bytes * h];

    unsafe {
        let src_ptr = mapped.pData as *const u8;
        for y in 0..h {
            std::ptr::copy_nonoverlapping(
                src_ptr.add(y * pitch),
                bgra.as_mut_ptr().add(y * row_bytes),
                row_bytes,
            );
        }
        ctx.Unmap(&staging, 0);
    }

    let capture_ms = (t0.elapsed().as_secs_f64() * 1000.0 * 100.0).round() / 100.0;
    Ok(CapturedFrame {
        monitor,
        width: w as u32,
        height: h as u32,
        capture_ms,
        bgra,
    })
}

#[cfg(not(windows))]
pub fn capture_dxgi_frame(_monitor_index: u32) -> Result<CapturedFrame, String> {
    Err("DXGI capture only supported on Windows.".into())
}

/// Offline Windows WinRT `OcrEngine` execution on a BGRA pixel buffer (zero cloud upload).
#[cfg(windows)]
pub fn ocr_bgra_frame(bgra: &[u8], width: u32, height: u32) -> Result<(String, Vec<String>, f64), String> {
    use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
    use windows::Media::Ocr::OcrEngine;
    use windows::Storage::Streams::DataWriter;

    if width == 0 || height == 0 || bgra.len() < (width as usize * height as usize * 4) {
        return Err("Invalid BGRA frame dimensions".into());
    }

    let t0 = Instant::now();
    let engine = OcrEngine::TryCreateFromUserProfileLanguages()
        .map_err(|e| format!("OcrEngine unavailable: {e}"))?;
    let max_dim = OcrEngine::MaxImageDimension().unwrap_or(2560).clamp(640, 2560);
    let (scaled_buf, ocr_w, ocr_h) = downscale_bgra_max_dim(bgra, width, height, max_dim);

    let writer = DataWriter::new().map_err(|e| format!("DataWriter::new failed: {e}"))?;
    writer
        .WriteBytes(&scaled_buf)
        .map_err(|e| format!("WriteBytes failed: {e}"))?;
    let buf = writer
        .DetachBuffer()
        .map_err(|e| format!("DetachBuffer failed: {e}"))?;

    let bitmap = SoftwareBitmap::CreateCopyFromBuffer(
        &buf,
        BitmapPixelFormat::Bgra8,
        ocr_w as i32,
        ocr_h as i32,
    )
    .map_err(|e| format!("SoftwareBitmap::CreateCopyFromBuffer failed: {e}"))?;

    let async_op = engine
        .RecognizeAsync(&bitmap)
        .map_err(|e| format!("RecognizeAsync failed: {e}"))?;
    let result = async_op
        .join()
        .map_err(|e| format!("OCR join failed: {e}"))?;

    let full_text = result
        .Text()
        .map(|h| h.to_string())
        .unwrap_or_default();
    let mut lines = Vec::new();
    if let Ok(iv) = result.Lines() {
        let cnt = iv.Size().unwrap_or(0);
        for i in 0..cnt {
            if let Ok(line) = iv.GetAt(i) {
                if let Ok(t) = line.Text() {
                    lines.push(t.to_string());
                }
            }
        }
    }

    let ocr_ms = (t0.elapsed().as_secs_f64() * 1000.0 * 100.0).round() / 100.0;
    Ok((full_text, lines, ocr_ms))
}

#[cfg(not(windows))]
pub fn ocr_bgra_frame(_bgra: &[u8], _width: u32, _height: u32) -> Result<(String, Vec<String>, f64), String> {
    Err("WinRT OCR only supported on Windows.".into())
}

/// Capture single DXGI desktop frame + run offline WinRT OCR + deterministic mining/TDD parsing.
pub fn scan_monitor_once(monitor_index: u32, mode: &str, ship_type: &str) -> Value {
    let monitors = list_monitors();
    let selected = monitors
        .iter()
        .find(|m| m.index == monitor_index)
        .or_else(|| monitors.iter().find(|m| m.primary))
        .or_else(|| monitors.first());
    let idx = selected.map(|m| m.index).unwrap_or(monitor_index);

    let frame = match capture_dxgi_frame(idx) {
        Ok(f) => f,
        Err(err) => {
            return json!({
                "ok": false,
                "mode": mode,
                "monitor_index": idx,
                "monitor_count": monitors.len(),
                "detail": err,
            });
        }
    };

    let (text, lines, ocr_ms) = match ocr_bgra_frame(&frame.bgra, frame.width, frame.height) {
        Ok(res) => res,
        Err(err) => {
            return json!({
                "ok": false,
                "mode": mode,
                "monitor": frame.monitor,
                "capture_ms": frame.capture_ms,
                "detail": err,
            });
        }
    };

    let mode_low = mode.trim().to_lowercase();
    let mining = if mode_low == "mining" || mode_low == "auto" {
        Some(parse_mining_scanner_ocr(&text, ship_type))
    } else {
        None
    };
    let terminal = if mode_low == "terminal" || mode_low == "auto" {
        Some(parse_tdd_terminal_ocr(&text))
    } else {
        None
    };

    let excerpt = sanitize_ocr_text(&text, 480);
    json!({
        "ok": true,
        "eac_safe": true,
        "mode": mode_low,
        "monitor": frame.monitor,
        "width": frame.width,
        "height": frame.height,
        "capture_ms": frame.capture_ms,
        "ocr_ms": ocr_ms,
        "line_count": lines.len(),
        "text_length": text.len(),
        "ocr_excerpt": excerpt,
        "mining_scan": mining,
        "terminal_scan": terminal,
    })
}

/// Auto-ingest validated TDD terminal OCR rows into AETHER's local SQLite Economy/UEX trade advisor.
pub fn ingest_vision_tdd_rows(
    uex: &crate::integrations::uex::UexTradeAdvisor,
    store: &crate::rag::store::MemoryStore,
    default_planet: &str,
    terminal_scan: &Value,
) -> usize {
    if terminal_scan["matched"].as_bool() != Some(true) {
        return 0;
    }
    let location = terminal_scan["location"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("TDD Terminal");
    let Some(rows) = terminal_scan["rows"].as_array() else {
        return 0;
    };
    let mut saved = 0usize;
    for row in rows.iter().take(12) {
        let Some(comm) = row["commodity"].as_str().map(str::trim).filter(|s| !s.is_empty()) else {
            continue;
        };
        let side = row["side"].as_str().unwrap_or("");
        let price = row["price_auec"].as_f64().unwrap_or(0.0);
        if price <= 0.0 {
            continue;
        }
        let (pb, ps) = if side.eq_ignore_ascii_case("BUY") {
            (Some(price), None)
        } else {
            (None, Some(price))
        };
        let scu = row["available_scu"].as_f64().unwrap_or(0.0);
        if uex
            .record_trade_execution_and_advance_plan(
                store,
                comm,
                location,
                default_planet,
                "OBSERVE",
                pb,
                ps,
                scu,
                "Auto-scanned via DXGI GPU Vision",
            )
            .is_ok()
        {
            saved += 1;
        }
    }
    saved
}
