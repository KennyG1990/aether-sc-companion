//! Native Win32 Raw Input / HID Flight Stick Listener (Dual VKB Gladiator NXT, Virpil, Thrustmaster, etc.).
//!
//! 100% EAC-Safe: uses standard read-only Windows Raw Input (`RIDEV_INPUTSINK`) and HID button parsing
//! (`HidP_GetUsages`) — supports up to 128 buttons per stick even while Star Citizen runs fullscreen.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::sync::broadcast;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HosasDeviceInfo {
    pub device_path: String,
    pub product_name: String,
    pub vendor_id: u16,
    pub product_id: u16,
    pub usage: u16,
    pub button_count: u16,
    pub is_vkb: bool,
    pub pressed_buttons: Vec<u16>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HosasButtonEvent {
    pub device_name: String,
    pub device_path: String,
    pub vendor_id: u16,
    pub button: u16,
    pub pressed: bool,
    pub timestamp: f64,
}

#[derive(Default)]
struct HosasInner {
    devices: HashMap<String, HosasDeviceInfo>,
    last_event: Option<HosasButtonEvent>,
    bound_ptt_device: String,
    bound_ptt_button: u16,
    ptt_active: bool,
    listener_running: bool,
}

pub struct HosasManager {
    inner: Arc<Mutex<HosasInner>>,
    tx: broadcast::Sender<HosasButtonEvent>,
}

fn now_epoch() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

impl HosasManager {
    pub fn new(bound_device: String, bound_button: u16) -> Self {
        let (tx, _) = broadcast::channel(64);
        let mgr = Self {
            inner: Arc::new(Mutex::new(HosasInner {
                bound_ptt_device: bound_device,
                bound_ptt_button: bound_button,
                ..Default::default()
            })),
            tx,
        };
        mgr.refresh_devices();
        mgr.spawn_background_listener();
        mgr
    }

    pub fn subscribe(&self) -> broadcast::Receiver<HosasButtonEvent> {
        self.tx.subscribe()
    }

    pub fn set_ptt_binding(&self, device_name: String, button: u16) {
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        g.bound_ptt_device = device_name;
        g.bound_ptt_button = button;
        g.ptt_active = false;
    }

    pub fn status_json(&self) -> serde_json::Value {
        let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let mut devices: Vec<HosasDeviceInfo> = g.devices.values().cloned().collect();
        devices.sort_by(|a, b| a.product_name.cmp(&b.product_name));
        serde_json::json!({
            "listener_running": g.listener_running,
            "device_count": devices.len(),
            "vkb_count": devices.iter().filter(|d| d.is_vkb).count(),
            "devices": devices,
            "bound_ptt_device": g.bound_ptt_device,
            "bound_ptt_button": g.bound_ptt_button,
            "ptt_active": g.ptt_active,
            "last_event": g.last_event,
        })
    }

    pub fn refresh_devices(&self) -> Vec<HosasDeviceInfo> {
        let found = enumerate_hid_sticks();
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let mut next_map = HashMap::new();
        for dev in &found {
            let mut copy = dev.clone();
            if let Some(prev) = g.devices.get(&dev.device_path) {
                copy.pressed_buttons = prev.pressed_buttons.clone();
            }
            next_map.insert(copy.device_path.clone(), copy);
        }
        g.devices = next_map;
        found
    }

    #[cfg(windows)]
    fn spawn_background_listener(&self) {
        let inner = Arc::clone(&self.inner);
        let tx = self.tx.clone();
        std::thread::Builder::new()
            .name("aether-hosas-rawinput".to_string())
            .spawn(move || {
                run_win32_raw_input_loop(inner, tx);
            })
            .ok();
    }

    #[cfg(not(windows))]
    fn spawn_background_listener(&self) {}
}

#[cfg(windows)]
fn query_hid_product_name(device_path: &str, vid: u16, pid: u16) -> String {
    use std::ptr;
    use windows_sys::Win32::Devices::HumanInterfaceDevice::HidD_GetProductString;
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    };

    let wide: Vec<u16> = device_path.encode_utf16().chain(std::iter::once(0)).collect();
    let handle = unsafe {
        CreateFileW(
            wide.as_ptr(),
            0, // Zero access mask lets us query HidD_GetProductString read-only without exclusive lock!
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            ptr::null(),
            OPEN_EXISTING,
            0,
            ptr::null_mut(),
        )
    };
    if !handle.is_null() && handle != INVALID_HANDLE_VALUE {
        let mut buf = [0u16; 128];
        let ok = unsafe {
            HidD_GetProductString(
                handle,
                buf.as_mut_ptr() as *mut _,
                (buf.len() * 2) as u32,
            )
        };
        unsafe {
            CloseHandle(handle);
        }
        if ok != 0 {
            let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            let s = String::from_utf16_lossy(&buf[..end]).trim().to_string();
            if !s.is_empty() {
                return s;
            }
        }
    }
    if vid == 0x231D {
        format!("VKBsim Flight Controller (PID {:04X})", pid)
    } else {
        format!("HID Controller ({:04X}:{:04X})", vid, pid)
    }
}

#[cfg(windows)]
fn count_buttons_from_preparsed(preparsed: &[u8]) -> u16 {
    use windows_sys::Win32::Devices::HumanInterfaceDevice::{
        HidP_GetButtonCaps, HidP_GetCaps, HidP_Input, HIDP_BUTTON_CAPS, HIDP_CAPS,
        HIDP_STATUS_SUCCESS,
    };
    if preparsed.is_empty() {
        return 0;
    }
    let mut caps: HIDP_CAPS = unsafe { std::mem::zeroed() };
    let status = unsafe { HidP_GetCaps(preparsed.as_ptr() as isize, &mut caps) };
    if status != HIDP_STATUS_SUCCESS || caps.NumberInputButtonCaps == 0 {
        return 0;
    }
    let mut cap_len = caps.NumberInputButtonCaps;
    let mut bcaps: Vec<HIDP_BUTTON_CAPS> = vec![unsafe { std::mem::zeroed() }; cap_len as usize];
    let st2 = unsafe {
        HidP_GetButtonCaps(
            HidP_Input,
            bcaps.as_mut_ptr(),
            &mut cap_len,
            preparsed.as_ptr() as isize,
        )
    };
    if st2 != HIDP_STATUS_SUCCESS {
        return 0;
    }
    let mut total: u16 = 0;
    for bc in bcaps.iter().take(cap_len as usize) {
        if bc.UsagePage == 0x09 {
            if bc.IsRange != 0 {
                let r = unsafe { bc.Anonymous.Range };
                if r.UsageMax >= r.UsageMin {
                    total = total.saturating_add(r.UsageMax - r.UsageMin + 1);
                }
            } else {
                total = total.saturating_add(1);
            }
        }
    }
    total
}

#[cfg(windows)]
pub fn enumerate_hid_sticks() -> Vec<HosasDeviceInfo> {
    use std::mem::size_of;
    use std::ptr;
    use windows_sys::Win32::UI::Input::{
        GetRawInputDeviceInfoW, GetRawInputDeviceList, RAWINPUTDEVICELIST, RIDI_DEVICEINFO,
        RIDI_DEVICENAME, RIDI_PREPARSEDDATA, RID_DEVICE_INFO, RIM_TYPEHID,
    };

    let mut num_devices: u32 = 0;
    let rc = unsafe {
        GetRawInputDeviceList(
            ptr::null_mut(),
            &mut num_devices,
            size_of::<RAWINPUTDEVICELIST>() as u32,
        )
    };
    if rc == u32::MAX || num_devices == 0 {
        return Vec::new();
    }

    let mut list: Vec<RAWINPUTDEVICELIST> = vec![unsafe { std::mem::zeroed() }; num_devices as usize];
    let fetched = unsafe {
        GetRawInputDeviceList(
            list.as_mut_ptr(),
            &mut num_devices,
            size_of::<RAWINPUTDEVICELIST>() as u32,
        )
    };
    if fetched == u32::MAX {
        return Vec::new();
    }

    let mut out = Vec::new();
    for item in list.iter().take(fetched as usize) {
        if item.dwType != RIM_TYPEHID {
            continue;
        }
        let mut info: RID_DEVICE_INFO = unsafe { std::mem::zeroed() };
        info.cbSize = size_of::<RID_DEVICE_INFO>() as u32;
        let mut info_size = info.cbSize;
        let r = unsafe {
            GetRawInputDeviceInfoW(
                item.hDevice,
                RIDI_DEVICEINFO,
                &mut info as *mut _ as *mut _,
                &mut info_size,
            )
        };
        if r == u32::MAX {
            continue;
        }
        let hid = unsafe { info.Anonymous.hid };
        // Generic Desktop (0x01) -> Joystick (0x04), Gamepad (0x05), Multi-axis Flight Controller (0x08)
        if hid.usUsagePage != 0x01 || !matches!(hid.usUsage, 0x04 | 0x05 | 0x08) {
            continue;
        }

        let mut name_len: u32 = 0;
        unsafe {
            GetRawInputDeviceInfoW(item.hDevice, RIDI_DEVICENAME, ptr::null_mut(), &mut name_len);
        }
        let mut name_buf = vec![0u16; name_len as usize];
        let path = if name_len > 0 {
            let nr = unsafe {
                GetRawInputDeviceInfoW(
                    item.hDevice,
                    RIDI_DEVICENAME,
                    name_buf.as_mut_ptr() as *mut _,
                    &mut name_len,
                )
            };
            if nr != u32::MAX {
                let end = name_buf.iter().position(|&c| c == 0).unwrap_or(name_buf.len());
                String::from_utf16_lossy(&name_buf[..end])
            } else {
                String::new()
            }
        } else {
            String::new()
        };

        let mut pp_len: u32 = 0;
        unsafe {
            GetRawInputDeviceInfoW(item.hDevice, RIDI_PREPARSEDDATA, ptr::null_mut(), &mut pp_len);
        }
        let mut pp_buf = vec![0u8; pp_len as usize];
        let btn_count = if pp_len > 0 {
            let pr = unsafe {
                GetRawInputDeviceInfoW(
                    item.hDevice,
                    RIDI_PREPARSEDDATA,
                    pp_buf.as_mut_ptr() as *mut _,
                    &mut pp_len,
                )
            };
            if pr != u32::MAX {
                count_buttons_from_preparsed(&pp_buf)
            } else {
                0
            }
        } else {
            0
        };

        let vid = hid.dwVendorId as u16;
        let pid = hid.dwProductId as u16;
        let product_name = query_hid_product_name(&path, vid, pid);
        let is_vkb = vid == 0x231D || product_name.to_lowercase().contains("vkb");

        out.push(HosasDeviceInfo {
            device_path: path,
            product_name,
            vendor_id: vid,
            product_id: pid,
            usage: hid.usUsage,
            button_count: btn_count,
            is_vkb,
            pressed_buttons: Vec::new(),
        });
    }
    out
}

#[cfg(not(windows))]
pub fn enumerate_hid_sticks() -> Vec<HosasDeviceInfo> {
    Vec::new()
}

#[cfg(windows)]
fn run_win32_raw_input_loop(inner: Arc<Mutex<HosasInner>>, tx: broadcast::Sender<HosasButtonEvent>) {
    use std::cell::RefCell;
    use std::mem::size_of;
    use std::ptr;
    use windows_sys::Win32::Devices::HumanInterfaceDevice::{
        HidP_GetUsages, HidP_Input, HIDP_STATUS_SUCCESS,
    };
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Input::{
        GetRawInputData, GetRawInputDeviceInfoW, RegisterRawInputDevices, HRAWINPUT, RAWINPUT,
        RAWINPUTDEVICE, RAWINPUTHEADER, RIDEV_INPUTSINK, RIDI_DEVICENAME, RIDI_PREPARSEDDATA,
        RID_INPUT, RIM_TYPEHID,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, RegisterClassExW,
        TranslateMessage, HWND_MESSAGE, MSG, WM_INPUT, WNDCLASSEXW,
    };

    struct ThreadCtx {
        inner: Arc<Mutex<HosasInner>>,
        tx: broadcast::Sender<HosasButtonEvent>,
        preparsed_cache: HashMap<isize, (String, Vec<u8>)>,
    }

    thread_local! {
        static CTX: RefCell<Option<ThreadCtx>> = const { RefCell::new(None) };
    }

    unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if msg == WM_INPUT {
            CTX.with(|cell| {
                if let Some(ctx) = cell.borrow_mut().as_mut() {
                    let hraw = lparam as HRAWINPUT;
                    let mut size: u32 = 0;
                    GetRawInputData(
                        hraw,
                        RID_INPUT,
                        ptr::null_mut(),
                        &mut size,
                        size_of::<RAWINPUTHEADER>() as u32,
                    );
                    if size == 0 || size > 4096 {
                        return;
                    }
                    let mut buf = vec![0u8; size as usize];
                    let read = GetRawInputData(
                        hraw,
                        RID_INPUT,
                        buf.as_mut_ptr() as *mut _,
                        &mut size,
                        size_of::<RAWINPUTHEADER>() as u32,
                    );
                    if read == u32::MAX || (read as usize) < size_of::<RAWINPUTHEADER>() {
                        return;
                    }
                    let raw = &*(buf.as_ptr() as *const RAWINPUT);
                    if raw.header.dwType != RIM_TYPEHID {
                        return;
                    }
                    let hdev = raw.header.hDevice as isize;
                    if !ctx.preparsed_cache.contains_key(&hdev) {
                        let mut nlen: u32 = 0;
                        GetRawInputDeviceInfoW(raw.header.hDevice, RIDI_DEVICENAME, ptr::null_mut(), &mut nlen);
                        let mut nbuf = vec![0u16; nlen as usize];
                        let dev_path = if nlen > 0
                            && GetRawInputDeviceInfoW(
                                raw.header.hDevice,
                                RIDI_DEVICENAME,
                                nbuf.as_mut_ptr() as *mut _,
                                &mut nlen,
                            ) != u32::MAX
                        {
                            let end = nbuf.iter().position(|&c| c == 0).unwrap_or(nbuf.len());
                            String::from_utf16_lossy(&nbuf[..end])
                        } else {
                            String::new()
                        };

                        let mut plen: u32 = 0;
                        GetRawInputDeviceInfoW(raw.header.hDevice, RIDI_PREPARSEDDATA, ptr::null_mut(), &mut plen);
                        let mut pbuf = vec![0u8; plen as usize];
                        if plen > 0 {
                            GetRawInputDeviceInfoW(
                                raw.header.hDevice,
                                RIDI_PREPARSEDDATA,
                                pbuf.as_mut_ptr() as *mut _,
                                &mut plen,
                            );
                        }
                        ctx.preparsed_cache.insert(hdev, (dev_path, pbuf));
                    }

                    let Some((dev_path, preparsed)) = ctx.preparsed_cache.get(&hdev) else {
                        return;
                    };
                    if preparsed.is_empty() {
                        return;
                    }
                    let hid_size = raw.data.hid.dwSizeHid as usize;
                    let hid_count = raw.data.hid.dwCount as usize;
                    if hid_size == 0 || hid_count == 0 {
                        return;
                    }
                    let report_ptr = raw.data.hid.bRawData.as_ptr() as *const u8;
                    let mut usages = [0u16; 128];
                    let mut usage_len: u32 = usages.len() as u32;
                    let st = HidP_GetUsages(
                        HidP_Input,
                        0x09, // HID Button Usage Page
                        0,
                        usages.as_mut_ptr(),
                        &mut usage_len,
                        preparsed.as_ptr() as isize,
                        report_ptr as *mut u8,
                        hid_size as u32,
                    );
                    if st != HIDP_STATUS_SUCCESS {
                        return;
                    }
                    let mut new_pressed: Vec<u16> = usages[..usage_len as usize].to_vec();
                    new_pressed.sort_unstable();
                    new_pressed.dedup();

                    let mut g = ctx.inner.lock().unwrap_or_else(|e| e.into_inner());
                    let Some(dev_info) = g.devices.get_mut(dev_path) else {
                        return;
                    };
                    let prev_set: HashSet<u16> = dev_info.pressed_buttons.iter().copied().collect();
                    let next_set: HashSet<u16> = new_pressed.iter().copied().collect();
                    if prev_set == next_set {
                        return;
                    }
                    let dev_name = dev_info.product_name.clone();
                    let vid = dev_info.vendor_id;
                    dev_info.pressed_buttons = new_pressed;

                    let ts = now_epoch();
                    let mut events = Vec::new();
                    for &btn in next_set.difference(&prev_set) {
                        events.push(HosasButtonEvent {
                            device_name: dev_name.clone(),
                            device_path: dev_path.clone(),
                            vendor_id: vid,
                            button: btn,
                            pressed: true,
                            timestamp: ts,
                        });
                    }
                    for &btn in prev_set.difference(&next_set) {
                        events.push(HosasButtonEvent {
                            device_name: dev_name.clone(),
                            device_path: dev_path.clone(),
                            vendor_id: vid,
                            button: btn,
                            pressed: false,
                            timestamp: ts,
                        });
                    }
                    for ev in events {
                        if !g.bound_ptt_device.is_empty()
                            && g.bound_ptt_button > 0
                            && ev.button == g.bound_ptt_button
                            && ev.device_name.to_lowercase().contains(&g.bound_ptt_device.to_lowercase())
                        {
                            g.ptt_active = ev.pressed;
                        }
                        g.last_event = Some(ev.clone());
                        let _ = ctx.tx.send(ev);
                    }
                }
            });
        }
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }

    CTX.with(|cell| {
        *cell.borrow_mut() = Some(ThreadCtx {
            inner: Arc::clone(&inner),
            tx,
            preparsed_cache: HashMap::new(),
        });
    });

    let class_name: Vec<u16> = "AetherHosasRawInputSink\0".encode_utf16().collect();
    let hinst = unsafe { GetModuleHandleW(ptr::null()) };
    let wc = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: 0,
        lpfnWndProc: Some(wnd_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinst,
        hIcon: ptr::null_mut(),
        hCursor: ptr::null_mut(),
        hbrBackground: ptr::null_mut(),
        lpszMenuName: ptr::null(),
        lpszClassName: class_name.as_ptr(),
        hIconSm: ptr::null_mut(),
    };
    unsafe { RegisterClassExW(&wc) };

    let hwnd = unsafe {
        CreateWindowExW(
            0,
            class_name.as_ptr(),
            class_name.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            ptr::null_mut(),
            hinst,
            ptr::null(),
        )
    };
    if hwnd.is_null() {
        return;
    }

    let rids = [
        RAWINPUTDEVICE {
            usUsagePage: 0x01,
            usUsage: 0x04, // Joystick (VKB Gladiator NXT, Virpil, Thrustmaster)
            dwFlags: RIDEV_INPUTSINK,
            hwndTarget: hwnd,
        },
        RAWINPUTDEVICE {
            usUsagePage: 0x01,
            usUsage: 0x05, // Gamepad
            dwFlags: RIDEV_INPUTSINK,
            hwndTarget: hwnd,
        },
        RAWINPUTDEVICE {
            usUsagePage: 0x01,
            usUsage: 0x08, // Multi-axis flight controller / throttle / pedals
            dwFlags: RIDEV_INPUTSINK,
            hwndTarget: hwnd,
        },
    ];
    let ok = unsafe {
        RegisterRawInputDevices(
            rids.as_ptr(),
            rids.len() as u32,
            size_of::<RAWINPUTDEVICE>() as u32,
        )
    };
    if ok == 0 {
        return;
    }

    {
        let mut g = inner.lock().unwrap_or_else(|e| e.into_inner());
        g.listener_running = true;
    }

    let mut msg: MSG = unsafe { std::mem::zeroed() };
    while unsafe { GetMessageW(&mut msg, ptr::null_mut(), 0, 0) } > 0 {
        unsafe {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
