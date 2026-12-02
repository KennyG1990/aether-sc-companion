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
