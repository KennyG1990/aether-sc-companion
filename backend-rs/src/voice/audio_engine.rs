//! SPEC-002: Native Windows WASAPI Auto-Ducking (`IAudioSessionManager2` + `ISimpleAudioVolume`),
//! WASAPI Microphone Capture (`IAudioClient` + `IAudioCaptureClient`), Energy/ZCR VAD & WAV Encoder.
//!
//! 100% EAC-Safe: PID resolution strictly uses `CreateToolhelp32Snapshot` (zero `OpenProcess`).

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AudioSessionSnapshot {
    pub pid: u32,
    pub process_name: String,
    pub current_volume: f32,
    pub muted: bool,
    pub targeted: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VadMetrics {
    pub sample_rate: u32,
    pub frame_count: usize,
    pub rms_linear: f32,
    pub rms_db: f32,
    pub peak: f32,
    pub zero_crossing_rate: f32,
    pub speech_detected: bool,
}

/// Deterministic RMS dBFS + Zero-Crossing Rate Voice Activity Detection on mono PCM float samples.
pub fn analyze_pcm_vad(samples: &[f32], sample_rate: u32) -> VadMetrics {
    if samples.is_empty() || sample_rate == 0 {
        return VadMetrics {
            sample_rate,
            frame_count: 0,
            rms_linear: 0.0,
            rms_db: -96.0,
            peak: 0.0,
            zero_crossing_rate: 0.0,
            speech_detected: false,
        };
    }

    let mut sum_sq = 0.0f64;
    let mut peak = 0.0f32;
    let mut zero_crossings = 0usize;
    let mut prev = samples[0];

    for (i, &raw) in samples.iter().enumerate() {
        let s = if raw.is_finite() { raw } else { 0.0 };
        let abs_s = s.abs();
        if abs_s > peak {
            peak = abs_s;
        }
        sum_sq += (s as f64) * (s as f64);
        if i > 0 && ((prev >= 0.0 && s < 0.0) || (prev < 0.0 && s >= 0.0)) {
            zero_crossings += 1;
        }
        prev = s;
    }

    let rms = (sum_sq / samples.len() as f64).sqrt() as f32;
    let rms_db = if rms > 1e-6 {
        20.0 * rms.log10()
    } else {
        -96.0
    };
    let zcr = zero_crossings as f32 / samples.len().max(1) as f32;
    // Human voice energy floor (-46 dBFS) with moderate ZCR band (0.01..=0.45)
    let speech_detected = rms_db > -46.0 && (0.01..=0.45).contains(&zcr);

    VadMetrics {
        sample_rate,
        frame_count: samples.len(),
        rms_linear: rms,
        rms_db: (rms_db * 10.0).round() / 10.0,
        peak: (peak * 1000.0).round() / 1000.0,
        zero_crossing_rate: (zcr * 1000.0).round() / 1000.0,
        speech_detected,
    }
}

/// Encode mono `f32` PCM samples `[-1.0, 1.0]` into a standard 16-bit PCM RIFF/WAVE file.
pub fn encode_pcm16_wav(samples: &[f32], sample_rate: u32) -> Vec<u8> {
    let rate = sample_rate.max(8_000);
    let data_bytes = (samples.len() * 2) as u32;
    let riff_size = 36u32.saturating_add(data_bytes);
    let byte_rate = rate.saturating_mul(2);

    let mut out = Vec::with_capacity(44 + samples.len() * 2);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_size.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes()); // PCM chunk size
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM format
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes()); // block align
    out.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());
    for &s in samples {
        let clamped = s.clamp(-1.0, 1.0);
        let q = (clamped * 32767.0).round() as i16;
        out.extend_from_slice(&q.to_le_bytes());
    }
    out
}

#[cfg(windows)]
struct ComGuard {
    should_uninit: bool,
}

#[cfg(windows)]
impl ComGuard {
    fn enter() -> Self {
        use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        // S_OK (0) or S_FALSE (1) require matching CoUninitialize; RPC_E_CHANGED_MODE does not.
        Self {
            should_uninit: hr.0 == 0 || hr.0 == 1,
        }
    }
}

#[cfg(windows)]
impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.should_uninit {
            unsafe {
                windows::Win32::System::Com::CoUninitialize();
            }
        }
    }
}

#[cfg(windows)]
fn snapshot_pid_names() -> HashMap<u32, String> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };

    let mut map = HashMap::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE || snap.is_null() {
            return map;
        }
        let mut pe: PROCESSENTRY32W = std::mem::zeroed();
        pe.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        if Process32FirstW(snap, &mut pe) != 0 {
            loop {
                let len = pe
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(pe.szExeFile.len());
                let name = String::from_utf16_lossy(&pe.szExeFile[..len]);
                map.insert(pe.th32ProcessID, name);
                if Process32NextW(snap, &mut pe) == 0 {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
    }
    map
}

#[cfg(windows)]
fn list_capture_device_names() -> Vec<String> {
    use windows::Win32::Media::Audio::{
        eCapture, MMDeviceEnumerator, DEVICE_STATE_ACTIVE, IMMDeviceEnumerator,
    };
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};

    let _com = ComGuard::enter();
    let mut names = Vec::new();
    unsafe {
        let Ok(enumerator) =
            CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
        else {
            return names;
        };
        let Ok(col) = enumerator.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE) else {
            return names;
        };
        let count = col.GetCount().unwrap_or(0);
        for i in 0..count {
            if let Ok(dev) = col.Item(i) {
                if let Ok(id_ptr) = dev.GetId() {
                    let id = id_ptr.to_string().unwrap_or_else(|_| format!("mic-{i}"));
                    windows::Win32::System::Com::CoTaskMemFree(Some(id_ptr.0 as *const _));
                    names.push(format!("WASAPI Capture #{}: {}", i + 1, id.chars().take(36).collect::<String>()));
                }
            }
        }
    }
    names
}

pub struct AudioDucker {
    active: Arc<AtomicBool>,
    saved_volumes: Arc<Mutex<HashMap<u32, f32>>>,
    ducked_at: Arc<Mutex<Option<Instant>>>,
}

impl AudioDucker {
    pub fn new() -> Arc<Self> {
        let ducker = Arc::new(Self {
            active: Arc::new(AtomicBool::new(false)),
            saved_volumes: Arc::new(Mutex::new(HashMap::new())),
            ducked_at: Arc::new(Mutex::new(None)),
        });

        // Safety watchdog: never allow game/music volume to stay ducked beyond 30 seconds.
        let wd = Arc::downgrade(&ducker);
        std::thread::Builder::new()
            .name("aether-duck-watchdog".into())
            .spawn(move || loop {
                std::thread::sleep(Duration::from_secs(2));
                let Some(d) = wd.upgrade() else {
                    break;
                };
                if d.active.load(Ordering::Relaxed) {
                    let expired = d
                        .ducked_at
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .map(|t| t.elapsed() >= Duration::from_secs(30))
                        .unwrap_or(false);
                    if expired {
                        let _ = d.restore();
                    }
                }
            })
            .ok();

        ducker
    }

    pub fn is_active(&self) -> bool {
        self.active.load(Ordering::Relaxed)
    }

    #[cfg(windows)]
    pub fn snapshot_sessions(&self, targets: &[String]) -> Vec<AudioSessionSnapshot> {
        use windows::core::Interface;
        use windows::Win32::Media::Audio::{
            eConsole, eRender, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator,
            ISimpleAudioVolume, MMDeviceEnumerator,
        };
        use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};

        let _com = ComGuard::enter();
        let pid_names = snapshot_pid_names();
        let target_set: HashSet<String> = targets
            .iter()
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty())
            .collect();

        let mut out = Vec::new();
        unsafe {
            let Ok(enumerator) =
                CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
            else {
                return out;
            };
            let Ok(device) = enumerator.GetDefaultAudioEndpoint(eRender, eConsole) else {
                return out;
            };
            let Ok(mgr) = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else {
                return out;
            };
            let Ok(session_enum) = mgr.GetSessionEnumerator() else {
                return out;
            };
            let count = session_enum.GetCount().unwrap_or(0);
            for i in 0..count {
                let Ok(ctrl) = session_enum.GetSession(i) else {
                    continue;
                };
                let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else {
                    continue;
                };
                let pid = ctrl2.GetProcessId().unwrap_or(0);
                if pid == 0 {
                    continue;
                }
                let Ok(vol) = ctrl.cast::<ISimpleAudioVolume>() else {
                    continue;
                };
                let current_volume = vol.GetMasterVolume().unwrap_or(1.0);
                let muted = vol.GetMute().map(|b| b.as_bool()).unwrap_or(false);
                let process_name = pid_names
                    .get(&pid)
                    .cloned()
                    .unwrap_or_else(|| format!("pid-{pid}"));
                let targeted = target_set.contains(&process_name.to_lowercase());
                out.push(AudioSessionSnapshot {
                    pid,
                    process_name,
                    current_volume,
                    muted,
                    targeted,
                });
            }
        }
        out
    }

    #[cfg(not(windows))]
    pub fn snapshot_sessions(&self, _targets: &[String]) -> Vec<AudioSessionSnapshot> {
        Vec::new()
    }

    #[cfg(windows)]
    pub fn duck_targets(&self, targets: &[String], duck_pct: u8) -> Value {
        use windows::core::Interface;
        use windows::Win32::Media::Audio::{
            eConsole, eRender, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator,
            ISimpleAudioVolume, MMDeviceEnumerator,
        };
        use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};

        let _com = ComGuard::enter();
        let pid_names = snapshot_pid_names();
        let target_set: HashSet<String> = targets
            .iter()
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty())
            .collect();
        let scale = (100u8.saturating_sub(duck_pct.clamp(10, 85)) as f32) / 100.0;
        let self_pid = std::process::id();

        let mut ducked_pids = Vec::new();
        let mut fade_targets: Vec<(windows::Win32::Media::Audio::ISimpleAudioVolume, f32, f32)> = Vec::new();
        let mut saved = self.saved_volumes.lock().unwrap_or_else(|e| e.into_inner());
        unsafe {
            if let Ok(enumerator) =
                CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
            {
                if let Ok(device) = enumerator.GetDefaultAudioEndpoint(eRender, eConsole) {
                    if let Ok(mgr) = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) {
                        if let Ok(session_enum) = mgr.GetSessionEnumerator() {
                            let count = session_enum.GetCount().unwrap_or(0);
                            for i in 0..count {
                                let Ok(ctrl) = session_enum.GetSession(i) else {
                                    continue;
                                };
                                let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else {
                                    continue;
                                };
                                let pid = ctrl2.GetProcessId().unwrap_or(0);
                                // Never duck AETHER's own process or idle system session 0
                                if pid == 0 || pid == self_pid {
                                    continue;
                                }
                                let pname = pid_names
                                    .get(&pid)
                                    .map(|s| s.to_lowercase())
                                    .unwrap_or_default();
                                if !target_set.contains(&pname) {
                                    continue;
                                }
                                let Ok(vol) = ctrl.cast::<ISimpleAudioVolume>() else {
                                    continue;
                                };
                                if let Ok(cur_vol) = vol.GetMasterVolume() {
                                    let baseline = *saved.entry(pid).or_insert(cur_vol);
                                    let target_vol = (baseline * scale).clamp(0.05, 1.0);
                                    ducked_pids.push(pid);
                                    fade_targets.push((vol, cur_vol, target_vol));
                                }
                            }
                        }
                    }
                }
            }
        }
        drop(saved);

        // Smooth 6-step attenuation ramp (~90ms total when >= 1 session matched; zero wait otherwise)
        if !fade_targets.is_empty() {
            const STEPS: usize = 6;
            for step in 1..=STEPS {
                let t = step as f32 / STEPS as f32;
                for (vol, start_v, end_v) in &fade_targets {
                    let level = (*start_v + (*end_v - *start_v) * t).clamp(0.05, 1.0);
                    unsafe {
                        let _ = vol.SetMasterVolume(level, std::ptr::null());
                    }
                }
                if step < STEPS {
                    std::thread::sleep(Duration::from_millis(15));
                }
            }
        }
        self.active.store(true, Ordering::Relaxed);
        *self.ducked_at.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());

        json!({
            "ok": true,
            "ducking_active": true,
            "duck_level_pct": duck_pct.clamp(10, 85),
            "ducked_count": ducked_pids.len(),
            "ducked_pids": ducked_pids,
        })
    }

    #[cfg(not(windows))]
    pub fn duck_targets(&self, _targets: &[String], duck_pct: u8) -> Value {
        self.active.store(true, Ordering::Relaxed);
        json!({"ok": true, "ducking_active": true, "duck_level_pct": duck_pct, "ducked_count": 0})
    }

    #[cfg(windows)]
    pub fn restore(&self) -> Value {
        use windows::core::Interface;
        use windows::Win32::Media::Audio::{
            eConsole, eRender, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator,
            ISimpleAudioVolume, MMDeviceEnumerator,
        };
        use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};

        let saved_map: HashMap<u32, f32> = {
            let mut g = self.saved_volumes.lock().unwrap_or_else(|e| e.into_inner());
            std::mem::take(&mut *g)
        };
        let mut restored_count = 0usize;

        if !saved_map.is_empty() {
            let _com = ComGuard::enter();
            let mut fade_up: Vec<(ISimpleAudioVolume, f32, f32)> = Vec::new();
            unsafe {
                if let Ok(enumerator) =
                    CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
                {
                    if let Ok(device) = enumerator.GetDefaultAudioEndpoint(eRender, eConsole) {
                        if let Ok(mgr) = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)
                        {
                            if let Ok(session_enum) = mgr.GetSessionEnumerator() {
                                let count = session_enum.GetCount().unwrap_or(0);
                                for i in 0..count {
                                    let Ok(ctrl) = session_enum.GetSession(i) else {
                                        continue;
                                    };
                                    let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else {
                                        continue;
                                    };
                                    let pid = ctrl2.GetProcessId().unwrap_or(0);
                                    if let Some(&orig) = saved_map.get(&pid) {
                                        if let Ok(vol) = ctrl.cast::<ISimpleAudioVolume>() {
                                            let cur = vol.GetMasterVolume().unwrap_or(orig);
                                            fade_up.push((vol, cur, orig.clamp(0.0, 1.0)));
                                            restored_count += 1;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if !fade_up.is_empty() {
                const STEPS: usize = 6;
                for step in 1..=STEPS {
                    let t = step as f32 / STEPS as f32;
                    for (vol, start_v, end_v) in &fade_up {
                        let level = (*start_v + (*end_v - *start_v) * t).clamp(0.0, 1.0);
                        unsafe {
                            let _ = vol.SetMasterVolume(level, std::ptr::null());
                        }
                    }
                    if step < STEPS {
                        std::thread::sleep(Duration::from_millis(20));
                    }
                }
            }
        }

        self.active.store(false, Ordering::Relaxed);
        *self.ducked_at.lock().unwrap_or_else(|e| e.into_inner()) = None;

        json!({
            "ok": true,
            "ducking_active": false,
            "restored_count": restored_count,
        })
    }

    #[cfg(not(windows))]
    pub fn restore(&self) -> Value {
        self.active.store(false, Ordering::Relaxed);
        json!({"ok": true, "ducking_active": false, "restored_count": 0})
    }

    pub fn status_json(&self, targets: &[String]) -> Value {
        let sessions = self.snapshot_sessions(targets);
        let targeted: Vec<&AudioSessionSnapshot> =
            sessions.iter().filter(|s| s.targeted).collect();
        #[cfg(windows)]
        let capture_devices = list_capture_device_names();
        #[cfg(not(windows))]
        let capture_devices: Vec<String> = Vec::new();

        json!({
            "wasapi_supported": cfg!(windows),
            "ducking_active": self.is_active(),
            "active_session_count": sessions.len(),
            "target_sessions": targeted,
            "all_sessions": sessions,
            "capture_devices": capture_devices,
            "capture_device_count": capture_devices.len(),
        })
    }
}

impl Drop for AudioDucker {
    fn drop(&mut self) {
        if self.active.load(Ordering::Relaxed) {
            let _ = self.restore();
        }
    }
}

/// Capture mono WAV audio + VAD metrics via native Windows WASAPI shared-mode mic capture (`100..=4000` ms).
#[cfg(windows)]
pub fn capture_wasapi_wav(duration_ms: u64) -> Result<(Value, Vec<u8>), String> {
    use windows::Win32::Media::Audio::{
        eCapture, eConsole, AUDCLNT_SHAREMODE_SHARED, IAudioCaptureClient, IAudioClient,
        IMMDeviceEnumerator, MMDeviceEnumerator, WAVEFORMATEX, WAVEFORMATEXTENSIBLE,
    };
    use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_ALL};

    let ms = duration_ms.clamp(100, 4000);
    let _com = ComGuard::enter();

    unsafe {
        let enumerator =
            CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
                .map_err(|e| format!("MMDeviceEnumerator error: {e}"))?;
        let device = enumerator
            .GetDefaultAudioEndpoint(eCapture, eConsole)
            .map_err(|e| format!("No active default WASAPI capture microphone detected ({e})."))?;
        let client: IAudioClient = device
            .Activate(CLSCTX_ALL, None)
            .map_err(|e| format!("IAudioClient activate failed: {e}"))?;
        let fmt_ptr: *mut WAVEFORMATEX = client
            .GetMixFormat()
            .map_err(|e| format!("GetMixFormat failed: {e}"))?;

        let wfx = std::ptr::read_unaligned(fmt_ptr);
        let sample_rate = wfx.nSamplesPerSec.max(8_000);
        let channels = wfx.nChannels.max(1) as usize;
        let bits = wfx.wBitsPerSample;
        let tag = wfx.wFormatTag;
        let is_float = if tag == 3 {
            true
        } else if tag == 0xFFFE {
            let ext = std::ptr::read_unaligned(fmt_ptr as *const WAVEFORMATEXTENSIBLE);
            ext.SubFormat.data1 == 3
        } else {
            false
        };

        let init_res = client.Initialize(
            AUDCLNT_SHAREMODE_SHARED,
            0,
            10_000_000,
            0,
            fmt_ptr,
            None,
        );
        CoTaskMemFree(Some(fmt_ptr as *const _));
        init_res.map_err(|e| format!("WASAPI Initialize failed: {e}"))?;

        let capture: IAudioCaptureClient = client
            .GetService()
            .map_err(|e| format!("IAudioCaptureClient failed: {e}"))?;
        client
            .Start()
            .map_err(|e| format!("WASAPI capture Start failed: {e}"))?;

        let max_samples = sample_rate as usize * 5; // 5-second hard anti-OOM sample cap
        let mut mono_samples: Vec<f32> =
            Vec::with_capacity(((sample_rate as usize * ms as usize) / 1000).min(max_samples));
        let deadline = Instant::now() + Duration::from_millis(ms);

        while Instant::now() < deadline && mono_samples.len() < max_samples {
            std::thread::sleep(Duration::from_millis(12));
            loop {
                let pkt = capture.GetNextPacketSize().unwrap_or(0);
                if pkt == 0 {
                    break;
                }
                let mut data_ptr: *mut u8 = std::ptr::null_mut();
                let mut num_frames: u32 = 0;
                let mut flags: u32 = 0;
                if capture
                    .GetBuffer(&mut data_ptr, &mut num_frames, &mut flags, None, None)
                    .is_err()
                {
                    break;
                }
                let room = max_samples.saturating_sub(mono_samples.len());
                let take_frames = (num_frames as usize).min(room);
                let silent = (flags & 0x2) != 0; // AUDCLNT_BUFFERFLAGS_SILENT
                if silent || data_ptr.is_null() {
                    mono_samples.resize(mono_samples.len() + take_frames, 0.0);
                } else if is_float && bits == 32 {
                    let total = take_frames * channels;
                    let bytes = std::slice::from_raw_parts(data_ptr, total * 4);
                    for frame in bytes.chunks_exact(channels * 4) {
                        let mut acc = 0.0f32;
                        for ch in frame.chunks_exact(4) {
                            let s = f32::from_le_bytes([ch[0], ch[1], ch[2], ch[3]]);
                            acc += if s.is_finite() { s } else { 0.0 };
                        }
                        mono_samples.push(acc / channels as f32);
                    }
                } else if !is_float && bits == 32 {
                    let total = take_frames * channels;
                    let bytes = std::slice::from_raw_parts(data_ptr, total * 4);
                    for frame in bytes.chunks_exact(channels * 4) {
                        let mut acc = 0.0f32;
                        for ch in frame.chunks_exact(4) {
                            acc += i32::from_le_bytes([ch[0], ch[1], ch[2], ch[3]]) as f32 / 2_147_483_648.0;
                        }
                        mono_samples.push(acc / channels as f32);
                    }
                } else if bits == 16 {
                    let total = take_frames * channels;
                    let bytes = std::slice::from_raw_parts(data_ptr, total * 2);
                    for frame in bytes.chunks_exact(channels * 2) {
                        let mut acc = 0.0f32;
                        for ch in frame.chunks_exact(2) {
                            acc += i16::from_le_bytes([ch[0], ch[1]]) as f32 / 32768.0;
                        }
                        mono_samples.push(acc / channels as f32);
                    }
                } else {
                    mono_samples.resize(mono_samples.len() + take_frames, 0.0);
                }
                let _ = capture.ReleaseBuffer(num_frames);
            }
        }
        let _ = client.Stop();

        let vad = analyze_pcm_vad(&mono_samples, sample_rate);
        let wav = encode_pcm16_wav(&mono_samples, sample_rate);
        let meta = json!({
            "ok": true,
            "duration_ms": ms,
            "sample_rate": sample_rate,
            "channels": channels,
            "bits_per_sample": bits,
            "float_format": is_float,
            "frame_count": vad.frame_count,
            "rms_db": vad.rms_db,
            "peak": vad.peak,
            "zero_crossing_rate": vad.zero_crossing_rate,
            "speech_detected": vad.speech_detected,
            "wav_bytes": wav.len(),
        });
        Ok((meta, wav))
    }
}

#[cfg(not(windows))]
pub fn capture_wasapi_wav(duration_ms: u64) -> Result<(Value, Vec<u8>), String> {
    let _ = duration_ms;
    Err("WASAPI only supported on Windows.".into())
}

/// Probe native Windows WASAPI shared-mode microphone capture for `duration_ms` (`100..=1500`).
pub fn probe_mic_capture(duration_ms: u64) -> Value {
    match capture_wasapi_wav(duration_ms.clamp(100, 1500)) {
        Ok((meta, _wav)) => meta,
        Err(detail) => json!({
            "ok": false,
            "duration_ms": duration_ms,
            "detail": detail,
        }),
    }
}

const ALLOWED_HF_DOWNLOAD_HOSTS: &[&str] = &[
    "huggingface.co",
    "cdn-lfs.huggingface.co",
    "cdn-lfs-us-1.huggingface.co",
    "cas-bridge.xethub.hf.co",
    "transfer.xethub.hf.co",
];
const MAX_HF_POINTER_BYTES: usize = 4096;
const MAX_WHISPER_MODEL_BYTES: u64 = 250 * 1024 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LocalWhisperStatus {
    pub local_whisper_url: String,
    pub cli_found: bool,
    pub cli_path: String,
    pub model_found: bool,
    pub model_path: String,
    pub available_models: Vec<String>,
    pub whisper_dir: String,
    pub mode: String,
}

pub fn is_allowed_whisper_cli_exe(path: &std::path::Path) -> bool {
    if !path.is_file() {
        return false;
    }
    let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
        return false;
    };
    matches!(
        name.to_ascii_lowercase().as_str(),
        "whisper-cli.exe" | "whisper.exe" | "main.exe" | "whisper-cli"
    )
}

pub fn detect_local_whisper_setup(
    data_dir: &std::path::Path,
    cfg: &crate::config::AetherConfig,
) -> LocalWhisperStatus {
    let whisper_dir = data_dir.join("whisper");
    let mut cli_path = String::new();
    let cfg_cli = cfg.local_whisper_cli_path.trim();
    if !cfg_cli.is_empty() {
        let p = std::path::Path::new(cfg_cli);
        if is_allowed_whisper_cli_exe(p) {
            cli_path = p.to_string_lossy().to_string();
        }
    }
    if cli_path.is_empty() {
        for cand_name in ["whisper-cli.exe", "whisper.exe", "main.exe"] {
            let cand = whisper_dir.join(cand_name);
            if is_allowed_whisper_cli_exe(&cand) {
                cli_path = cand.to_string_lossy().to_string();
                break;
            }
        }
    }

    let mut available_models = Vec::new();
    if whisper_dir.is_dir() {
        if let Ok(rd) = std::fs::read_dir(&whisper_dir) {
            for ent in rd.flatten() {
                let p = ent.path();
                if p.is_file() {
                    if let Some(name) = p.file_name().and_then(|s| s.to_str()) {
                        let low = name.to_ascii_lowercase();
                        if low.starts_with("ggml-") && low.ends_with(".bin") {
                            available_models.push(name.to_string());
                        }
                    }
                }
            }
        }
    }
    available_models.sort();

    let mut model_path = String::new();
    let cfg_model = cfg.local_whisper_model_path.trim();
    if !cfg_model.is_empty() {
        let p = std::path::Path::new(cfg_model);
        if p.is_file() {
            model_path = p.to_string_lossy().to_string();
        }
    }
    if model_path.is_empty() {
        for pref in ["ggml-base.en.bin", "ggml-tiny.en.bin"] {
            let cand = whisper_dir.join(pref);
            if cand.is_file() {
                model_path = cand.to_string_lossy().to_string();
                break;
            }
        }
        if model_path.is_empty() {
            if let Some(first) = available_models.first() {
                let cand = whisper_dir.join(first);
                if cand.is_file() {
                    model_path = cand.to_string_lossy().to_string();
                }
            }
        }
    }

    let cli_found = !cli_path.is_empty();
    let model_found = !model_path.is_empty();
    let mode = if !cfg.local_whisper_url.trim().is_empty()
        && crate::security::is_loopback_endpoint(&cfg.local_whisper_url)
    {
        "local_whisper_server".to_string()
    } else if cli_found && model_found {
        "local_whisper_cli".to_string()
    } else {
        "player2_or_pluggable".to_string()
    };

    LocalWhisperStatus {
        local_whisper_url: cfg.local_whisper_url.clone(),
        cli_found,
        cli_path,
        model_found,
        model_path,
        available_models,
        whisper_dir: whisper_dir.to_string_lossy().to_string(),
        mode,
    }
}

pub fn transcribe_via_local_whisper_cli(
    cli_path: &str,
    model_path: &str,
    data_dir: &std::path::Path,
    wav_bytes: &[u8],
    prompt: Option<&str>,
) -> Result<String, String> {
    let cli = std::path::Path::new(cli_path.trim());
    if !is_allowed_whisper_cli_exe(cli) {
        return Err("Rejected disallowed whisper CLI binary path.".into());
    }
    let model = std::path::Path::new(model_path.trim());
    if !model.is_file() {
        return Err("GGML model file not found.".into());
    }
    if wav_bytes.len() < 44 {
        return Ok(String::new());
    }

    let tmp_dir = data_dir.join("whisper").join("tmp");
    std::fs::create_dir_all(&tmp_dir).map_err(|e| format!("Failed creating whisper tmp dir: {e}"))?;
    let tmp_wav = tmp_dir.join(format!("stt_{}.wav", uuid::Uuid::new_v4()));
    if let Err(e) = std::fs::write(&tmp_wav, wav_bytes) {
        return Err(format!("Failed writing temp WAV: {e}"));
    }

    let mut cmd = std::process::Command::new(cli);
    cmd.arg("-m")
        .arg(model)
        .arg("-f")
        .arg(&tmp_wav)
        .arg("-nt")
        .arg("-np");
    if let Some(p) = prompt.map(str::trim).filter(|s| !s.is_empty()) {
        cmd.arg("--prompt").arg(p);
    }
    cmd.stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let spawn_res = cmd.spawn();
    let mut child = match spawn_res {
        Ok(c) => c,
        Err(e) => {
            let _ = std::fs::remove_file(&tmp_wav);
            return Err(format!("Failed spawning whisper CLI: {e}"));
        }
    };

    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        match child.try_wait() {
            Ok(Some(_status)) => break,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = std::fs::remove_file(&tmp_wav);
                    return Err("Local whisper CLI timed out after 15s.".into());
                }
                std::thread::sleep(Duration::from_millis(40));
            }
            Err(e) => {
                let _ = child.kill();
                let _ = std::fs::remove_file(&tmp_wav);
                return Err(format!("Whisper CLI wait failed: {e}"));
            }
        }
    }

    let output = child.wait_with_output();
    let _ = std::fs::remove_file(&tmp_wav);
    let out = output.map_err(|e| format!("Whisper CLI output error: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!("Whisper CLI failed: {}", err.trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

pub fn parse_hf_lfs_pointer(raw: &str) -> Result<(String, u64), String> {
    let mut oid_hex: Option<String> = None;
    let mut size_val: Option<u64> = None;
    for line in raw.lines() {
        let l = line.trim();
        if let Some(rest) = l.strip_prefix("oid sha256:") {
            let hex = rest.trim().to_ascii_lowercase();
            if hex.len() == 64 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
                oid_hex = Some(hex);
            }
        } else if let Some(rest) = l.strip_prefix("size ") {
            if let Ok(sz) = rest.trim().parse::<u64>() {
                size_val = Some(sz);
            }
        }
    }
    match (oid_hex, size_val) {
        (Some(hex), Some(sz)) if sz > 0 && sz <= MAX_WHISPER_MODEL_BYTES => Ok((hex, sz)),
        _ => Err("Invalid Hugging Face LFS pointer (missing sha256 oid or size exceeds 250 MiB).".into()),
    }
}

pub fn is_allowed_hf_download_url(raw: &str, allow_loopback_test: bool) -> bool {
    let Ok(parsed) = url::Url::parse(raw.trim()) else {
        return false;
    };
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return false;
    }
    let Some(host) = parsed.host_str() else {
        return false;
    };
    let host_low = host.to_ascii_lowercase();
    if parsed.scheme() == "https" && ALLOWED_HF_DOWNLOAD_HOSTS.contains(&host_low.as_str()) {
        return true;
    }
    allow_loopback_test
        && parsed.scheme() == "http"
        && (host_low == "127.0.0.1" || host_low == "localhost")
}

async fn get_allowlisted_no_redirect(
    client: &reqwest::Client,
    start_url: &str,
    allow_loopback_test: bool,
) -> Result<reqwest::Response, String> {
    let mut current = start_url.to_string();
    for _ in 0..=3 {
        if !is_allowed_hf_download_url(&current, allow_loopback_test) {
            return Err(format!("Blocked unallowlisted Whisper download URL: {current}"));
        }
        let resp = client
            .get(&current)
            .send()
            .await
            .map_err(|e| format!("Download request failed: {e}"))?;
        if resp.status().is_redirection() {
            let loc = resp
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|v| v.to_str().ok())
                .ok_or_else(|| "Redirect missing Location header".to_string())?;
            let resolved = url::Url::parse(&current)
                .and_then(|base| base.join(loc))
                .map_err(|e| format!("Invalid redirect URL: {e}"))?;
            current = resolved.to_string();
            continue;
        }
        if !resp.status().is_success() {
            return Err(format!("HTTP {} from {current}", resp.status().as_u16()));
        }
        return Ok(resp);
    }
    Err("Too many redirects while downloading Whisper model.".into())
}

pub async fn download_whisper_ggml_model(
    data_dir: &std::path::Path,
    model_id: &str,
    pointer_base_override: Option<&str>,
    resolve_base_override: Option<&str>,
    allow_loopback_test: bool,
) -> Result<Value, String> {
    let filename = match model_id.trim() {
        "tiny.en" => "ggml-tiny.en.bin",
        "base.en" => "ggml-base.en.bin",
        _ => return Err("Unsupported Whisper model ID (allowed: tiny.en, base.en).".into()),
    };
    let pointer_base = pointer_base_override
        .unwrap_or("https://huggingface.co/ggerganov/whisper.cpp/raw/main")
        .trim_end_matches('/');
    let resolve_base = resolve_base_override
        .unwrap_or("https://huggingface.co/ggerganov/whisper.cpp/resolve/main")
        .trim_end_matches('/');
    let pointer_url = format!("{pointer_base}/{filename}");
    let resolve_url = format!("{resolve_base}/{filename}");

    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(120))
        .build()
        .map_err(|e| format!("HTTP client build error: {e}"))?;

    let ptr_resp = get_allowlisted_no_redirect(&client, &pointer_url, allow_loopback_test).await?;
    let mut ptr_bytes = Vec::new();
    let mut ptr_stream = ptr_resp.bytes_stream();
    use futures_util::StreamExt;
    while let Some(chunk) = ptr_stream.next().await {
        let b = chunk.map_err(|e| format!("LFS pointer stream error: {e}"))?;
        if ptr_bytes.len() + b.len() > MAX_HF_POINTER_BYTES {
            return Err("Hugging Face LFS pointer exceeded 4 KiB safety limit.".into());
        }
        ptr_bytes.extend_from_slice(&b);
    }
    let ptr_text = String::from_utf8(ptr_bytes)
        .map_err(|_| "Hugging Face LFS pointer was not valid UTF-8.".to_string())?;
    let (expected_sha256, expected_size) = parse_hf_lfs_pointer(&ptr_text)?;

    let whisper_dir = data_dir.join("whisper");
    std::fs::create_dir_all(&whisper_dir)
        .map_err(|e| format!("Failed creating whisper dir: {e}"))?;
    let part_path = whisper_dir.join(format!("{filename}.part"));
    let final_path = whisper_dir.join(filename);
    let _ = std::fs::remove_file(&part_path);

    let bin_resp = match get_allowlisted_no_redirect(&client, &resolve_url, allow_loopback_test).await {
        Ok(r) => r,
        Err(e) => {
            let _ = std::fs::remove_file(&part_path);
            return Err(e);
        }
    };

    use sha2::{Digest, Sha256};
    use std::io::Write;
    let mut file = match std::fs::File::create(&part_path) {
        Ok(f) => f,
        Err(e) => return Err(format!("Failed creating part file: {e}")),
    };
    let mut hasher = Sha256::new();
    let mut total_bytes: u64 = 0;
    let mut bin_stream = bin_resp.bytes_stream();
    while let Some(chunk) = bin_stream.next().await {
        let b = match chunk {
            Ok(b) => b,
            Err(e) => {
                drop(file);
                let _ = std::fs::remove_file(&part_path);
                return Err(format!("Model stream read failed: {e}"));
            }
        };
        total_bytes = total_bytes.saturating_add(b.len() as u64);
        if total_bytes > expected_size || total_bytes > MAX_WHISPER_MODEL_BYTES {
            drop(file);
            let _ = std::fs::remove_file(&part_path);
            return Err("Downloaded Whisper model exceeded declared LFS size.".into());
        }
        hasher.update(&b);
        if let Err(e) = file.write_all(&b) {
            drop(file);
            let _ = std::fs::remove_file(&part_path);
            return Err(format!("Failed writing model part: {e}"));
        }
    }
    if let Err(e) = file.flush() {
        drop(file);
        let _ = std::fs::remove_file(&part_path);
        return Err(format!("Failed flushing model part: {e}"));
    }
    drop(file);

    if total_bytes != expected_size {
        let _ = std::fs::remove_file(&part_path);
        return Err(format!(
            "Downloaded model size mismatch (got {total_bytes} bytes, expected {expected_size})."
        ));
    }
    let computed_sha256 = hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    if !crate::updater::constant_time_hex_eq(&computed_sha256, &expected_sha256) {
        let _ = std::fs::remove_file(&part_path);
        return Err("Downloaded Whisper model SHA-256 verification failed; partial artifact deleted.".into());
    }

    if final_path.exists() {
        let _ = std::fs::remove_file(&final_path);
    }
    if let Err(e) = std::fs::rename(&part_path, &final_path) {
        let _ = std::fs::remove_file(&part_path);
        return Err(format!("Failed promoting verified Whisper model: {e}"));
    }

    Ok(json!({
        "ok": true,
        "model": model_id,
        "filename": filename,
        "model_path": final_path.to_string_lossy().to_string(),
        "size_bytes": total_bytes,
        "sha256": computed_sha256,
        "verified": true,
    }))
}
