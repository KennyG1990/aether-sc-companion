//! Native Rust Desktop Shell (`tao` + `wry` Edge WebView2), Win32 System Tray (`Shell_NotifyIconW`),
//! and 100% EAC-Safe Click-Through Star Citizen HUD Overlay (`WS_EX_LAYERED | WS_EX_TRANSPARENT`).

use std::net::TcpListener;
use std::process::Command;
use std::sync::{
    atomic::{AtomicBool, AtomicIsize, Ordering},
    Arc,
};
type PathBufCandidate = std::path::PathBuf;

#[derive(Debug, Clone)]
pub enum DesktopCommand {
    SetOverlayVisible(bool),
    ShowMainWindow,
    HideToTray,
    ToggleMainWindow,
    SetMinimizeToTray(bool),
    Quit,
}

#[derive(Debug)]
pub struct DesktopUiState {
    pub tray_supported: AtomicBool,
    pub tray_active: AtomicBool,
    pub main_visible: AtomicBool,
    pub minimize_to_tray: AtomicBool,
    pub overlay_visible: AtomicBool,
    pub quit_requested: AtomicBool,
    #[cfg(windows)]
    tray_hwnd: AtomicIsize,
}

impl DesktopUiState {
    pub fn new(minimize_to_tray: bool) -> Arc<Self> {
        Arc::new(Self {
            tray_supported: AtomicBool::new(cfg!(windows)),
            tray_active: AtomicBool::new(false),
            main_visible: AtomicBool::new(true),
            minimize_to_tray: AtomicBool::new(minimize_to_tray),
            overlay_visible: AtomicBool::new(false),
            quit_requested: AtomicBool::new(false),
            #[cfg(windows)]
            tray_hwnd: AtomicIsize::new(0),
        })
    }

    /// Deterministic state-machine transition used by both the desktop event loop and HTTP API tests.
    pub fn apply_state_command(&self, cmd: &DesktopCommand) {
        match cmd {
            DesktopCommand::SetOverlayVisible(v) => {
                self.overlay_visible.store(*v, Ordering::Relaxed);
            }
            DesktopCommand::ShowMainWindow => {
                self.main_visible.store(true, Ordering::Relaxed);
            }
            DesktopCommand::HideToTray => {
                self.main_visible.store(false, Ordering::Relaxed);
            }
            DesktopCommand::ToggleMainWindow => {
                let prev = self.main_visible.load(Ordering::Relaxed);
                self.main_visible.store(!prev, Ordering::Relaxed);
            }
            DesktopCommand::SetMinimizeToTray(v) => {
                self.minimize_to_tray.store(*v, Ordering::Relaxed);
            }
            DesktopCommand::Quit => {
                self.quit_requested.store(true, Ordering::Relaxed);
                self.tray_active.store(false, Ordering::Relaxed);
            }
        }
    }

    pub fn status_json(&self) -> serde_json::Value {
        serde_json::json!({
            "supported": self.tray_supported.load(Ordering::Relaxed),
            "tray_active": self.tray_active.load(Ordering::Relaxed),
            "main_visible": self.main_visible.load(Ordering::Relaxed),
            "minimize_to_tray": self.minimize_to_tray.load(Ordering::Relaxed),
            "overlay_visible": self.overlay_visible.load(Ordering::Relaxed),
        })
    }

    #[cfg(windows)]
    fn close_tray_window(&self) {
        let raw = self.tray_hwnd.swap(0, Ordering::Relaxed);
        self.tray_active.store(false, Ordering::Relaxed);
        if raw != 0 {
            use windows_sys::Win32::Foundation::HWND;
            use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};
            unsafe {
                PostMessageW(raw as HWND, WM_CLOSE, 0, 0);
            }
        }
    }
}

pub fn find_free_port(start: u16, end: u16) -> u16 {
    for p in start..=end {
        if TcpListener::bind(("127.0.0.1", p)).is_ok() {
            return p;
        }
    }
    if let Ok(listener) = TcpListener::bind(("127.0.0.1", 0)) {
        if let Ok(addr) = listener.local_addr() {
            return addr.port();
        }
    }
    start
}

pub fn synthesize_orb_rgba_32x32() -> Vec<u8> {
    let mut rgba = vec![0u8; 32 * 32 * 4];
    for y in 0..32 {
        for x in 0..32 {
            let dx = x as f32 - 15.5;
            let dy = y as f32 - 15.5;
            let r = (dx * dx + dy * dy).sqrt();
            let idx = (y * 32 + x) * 4;
            if r <= 5.5 {
                let fall = 1.0 - (r / 6.0);
                rgba[idx] = (70.0 + 170.0 * fall) as u8;
                rgba[idx + 1] = 245;
                rgba[idx + 2] = 230;
                rgba[idx + 3] = 255;
            } else if r <= 13.5 {
                let ring = ((r - 9.8).abs() < 1.3) as i32 as f32;
                let glow = (1.0 - (r - 5.5) / 8.5).clamp(0.0, 1.0);
                rgba[idx] = 20;
                rgba[idx + 1] = (140.0 + 85.0 * glow.max(ring)) as u8;
                rgba[idx + 2] = (135.0 + 80.0 * glow.max(ring)) as u8;
                rgba[idx + 3] = ((glow * 0.65 + ring * 0.35).clamp(0.0, 1.0) * 235.0) as u8;
            } else if r <= 15.5 {
                rgba[idx] = 10;
                rgba[idx + 1] = 55;
                rgba[idx + 2] = 65;
                rgba[idx + 3] = 120;
            }
        }
    }
    rgba
}

fn launch_browser_app_fallback(url: &str) {
    if !url.starts_with("http://127.0.0.1:") {
        return;
    }
    let mut candidates: Vec<PathBufCandidate> = Vec::new();
    for env_key in ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"] {
        if let Ok(base) = std::env::var(env_key) {
            let b = std::path::PathBuf::from(base);
            candidates.push(b.join(r"Microsoft\Edge\Application\msedge.exe"));
            candidates.push(b.join(r"Google\Chrome\Application\chrome.exe"));
        }
    }
    for fixed in [
        r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
        r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
        r"C:\Program Files\Google\Chrome\Application\chrome.exe",
    ] {
        let p = std::path::PathBuf::from(fixed);
        if !candidates.contains(&p) {
            candidates.push(p);
        }
    }
    for c in candidates {
        if c.is_file() {
            if Command::new(&c)
                .arg(format!("--app={url}"))
                .arg("--window-size=1280,840")
                .spawn()
                .is_ok()
            {
                return;
            }
        }
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        let op: Vec<u16> = "open\0".encode_utf16().collect();
        let u: Vec<u16> = format!("{url}\0").encode_utf16().collect();
        unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                op.as_ptr(),
                u.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            );
        }
    }
}

#[cfg(windows)]
fn apply_clickthrough_overlay_styles(window: &tao::window::Window) {
    use tao::platform::windows::WindowExtWindows;
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, SetWindowLongPtrW, GWL_EXSTYLE, WS_EX_LAYERED, WS_EX_NOACTIVATE,
        WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
    };

    let _ = window.set_ignore_cursor_events(true);
    let hwnd = window.hwnd() as HWND;
    unsafe {
        let cur = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let next = cur
            | (WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) as isize;
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, next);
    }
}

#[cfg(windows)]
const WM_TRAY_CALLBACK: u32 = windows_sys::Win32::UI::WindowsAndMessaging::WM_USER + 42;
#[cfg(windows)]
const ID_TRAY_TOGGLE_DECK: usize = 1001;
#[cfg(windows)]
const ID_TRAY_TOGGLE_OVERLAY: usize = 1002;
#[cfg(windows)]
const ID_TRAY_QUIT: usize = 1003;

#[cfg(windows)]
struct TrayContext {
    proxy: tao::event_loop::EventLoopProxy<DesktopCommand>,
    ui_state: Arc<DesktopUiState>,
    taskbar_created_msg: u32,
    nid: windows_sys::Win32::UI::Shell::NOTIFYICONDATAW,
}

/// Build a 32x32 top-down premultiplied ARGB `HICON` via `CreateDIBSection` + `CreateIconIndirect`.
#[cfg(windows)]
pub unsafe fn create_orb_hicon_32x32() -> windows_sys::Win32::UI::WindowsAndMessaging::HICON {
    use windows_sys::Win32::Graphics::Gdi::{
        CreateBitmap, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject,
        BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{CreateIcon, CreateIconIndirect, ICONINFO};

    let rgba = synthesize_orb_rgba_32x32();
    let mut bgra = vec![0u8; rgba.len()];
    for (i, ch) in rgba.chunks_exact(4).enumerate() {
        let a = ch[3] as f32 / 255.0;
        let o = i * 4;
        bgra[o] = (ch[2] as f32 * a).round() as u8;
        bgra[o + 1] = (ch[1] as f32 * a).round() as u8;
        bgra[o + 2] = (ch[0] as f32 * a).round() as u8;
        bgra[o + 3] = ch[3];
    }

    let mut bmi: BITMAPINFO = std::mem::zeroed();
    bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    bmi.bmiHeader.biWidth = 32;
    bmi.bmiHeader.biHeight = -32; // top-down DIB
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = BI_RGB;

    let hdc = CreateCompatibleDC(std::ptr::null_mut());
    let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
    let hbm_color = CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
    if !hdc.is_null() {
        DeleteDC(hdc);
    }

    let mut hicon: windows_sys::Win32::UI::WindowsAndMessaging::HICON = std::ptr::null_mut();
    if !hbm_color.is_null() && !bits.is_null() {
        std::ptr::copy_nonoverlapping(bgra.as_ptr(), bits as *mut u8, bgra.len());
        let hbm_mask = CreateBitmap(32, 32, 1, 1, std::ptr::null());
        if !hbm_mask.is_null() {
            let ii = ICONINFO {
                fIcon: 1,
                xHotspot: 0,
                yHotspot: 0,
                hbmMask: hbm_mask,
                hbmColor: hbm_color,
            };
            hicon = CreateIconIndirect(&ii);
            let _ = DeleteObject(hbm_mask);
        }
        let _ = DeleteObject(hbm_color);
    }

    if hicon.is_null() {
        let and_mask = vec![0u8; 32 * 32 / 8];
        hicon = CreateIcon(
            std::ptr::null_mut(),
            32,
            32,
            1,
            32,
            and_mask.as_ptr(),
            bgra.as_ptr(),
        );
    }
    hicon
}

#[cfg(windows)]
unsafe extern "system" fn tray_wnd_proc(
    hwnd: windows_sys::Win32::Foundation::HWND,
    msg: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::UI::Shell::{Shell_NotifyIconW, NIM_ADD};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, DefWindowProcW, DestroyMenu, GetCursorPos, GetWindowLongPtrW,
        PostMessageW, PostQuitMessage, SetForegroundWindow, SetWindowLongPtrW, TrackPopupMenu,
        GWLP_USERDATA, MF_SEPARATOR, MF_STRING, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_NONOTIFY,
        TPM_RETURNCMD, WM_CLOSE, WM_DESTROY, WM_LBUTTONDBLCLK, WM_NCCREATE, WM_NULL, WM_RBUTTONUP,
    };

    if msg == WM_NCCREATE {
        let cs = lparam as *const windows_sys::Win32::UI::WindowsAndMessaging::CREATESTRUCTW;
        if !cs.is_null() {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, (*cs).lpCreateParams as isize);
        }
        return 1;
    }

    let ctx_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut TrayContext;
    if !ctx_ptr.is_null() {
        let ctx = &*ctx_ptr;
        if ctx.taskbar_created_msg != 0 && msg == ctx.taskbar_created_msg {
            if ctx.nid.cbSize > 0 && Shell_NotifyIconW(NIM_ADD, &ctx.nid) != 0 {
                ctx.ui_state.tray_active.store(true, Ordering::Relaxed);
            }
            return 0;
        }
        if msg == WM_TRAY_CALLBACK {
            let ev = (lparam as u32) & 0xffff;
            if ev == WM_LBUTTONDBLCLK {
                let _ = ctx.proxy.send_event(DesktopCommand::ToggleMainWindow);
                return 0;
            }
            if ev == WM_RBUTTONUP {
                let hmenu = CreatePopupMenu();
                if !hmenu.is_null() {
                    let show_lbl: Vec<u16> = if ctx.ui_state.main_visible.load(Ordering::Relaxed) {
                        "Hide AETHER Deck to Tray\0".encode_utf16().collect()
                    } else {
                        "Show AETHER Deck\0".encode_utf16().collect()
                    };
                    let ov_lbl: Vec<u16> = if ctx.ui_state.overlay_visible.load(Ordering::Relaxed) {
                        "Hide Click-Through HUD Overlay\0".encode_utf16().collect()
                    } else {
                        "Show Click-Through HUD Overlay\0".encode_utf16().collect()
                    };
                    let quit_lbl: Vec<u16> = "Quit AETHER\0".encode_utf16().collect();

                    AppendMenuW(hmenu, MF_STRING, ID_TRAY_TOGGLE_DECK, show_lbl.as_ptr());
                    AppendMenuW(hmenu, MF_STRING, ID_TRAY_TOGGLE_OVERLAY, ov_lbl.as_ptr());
                    AppendMenuW(hmenu, MF_SEPARATOR, 0, std::ptr::null());
                    AppendMenuW(hmenu, MF_STRING, ID_TRAY_QUIT, quit_lbl.as_ptr());

                    let mut pt = POINT { x: 0, y: 0 };
                    let _ = GetCursorPos(&mut pt);
                    let _ = SetForegroundWindow(hwnd);
                    let cmd_id = TrackPopupMenu(
                        hmenu,
                        TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RETURNCMD | TPM_NONOTIFY,
                        pt.x,
                        pt.y,
                        0,
                        hwnd,
                        std::ptr::null(),
                    );
                    let _ = PostMessageW(hwnd, WM_NULL, 0, 0);
                    let _ = DestroyMenu(hmenu);

                    match cmd_id as usize {
                        ID_TRAY_TOGGLE_DECK => {
                            let _ = ctx.proxy.send_event(DesktopCommand::ToggleMainWindow);
                        }
                        ID_TRAY_TOGGLE_OVERLAY => {
                            let cur = ctx.ui_state.overlay_visible.load(Ordering::Relaxed);
                            let _ = ctx.proxy.send_event(DesktopCommand::SetOverlayVisible(!cur));
                        }
                        ID_TRAY_QUIT => {
                            let _ = ctx.proxy.send_event(DesktopCommand::Quit);
                        }
                        _ => {}
                    }
                }
                return 0;
            }
        }
    }
    if msg == WM_CLOSE {
        windows_sys::Win32::UI::WindowsAndMessaging::DestroyWindow(hwnd);
        return 0;
    } else if msg == WM_DESTROY {
        if !ctx_ptr.is_null() {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            drop(Box::from_raw(ctx_ptr));
        }
        PostQuitMessage(0);
        return 0;
    }

    DefWindowProcW(hwnd, msg, wparam, lparam)
}

#[cfg(windows)]
fn spawn_tray_icon_thread(
    proxy: tao::event_loop::EventLoopProxy<DesktopCommand>,
    ui_state: Arc<DesktopUiState>,
) {
    std::thread::Builder::new()
        .name("aether-tray".into())
        .spawn(move || unsafe {
            use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
            use windows_sys::Win32::UI::Shell::{
                Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE,
                NOTIFYICONDATAW,
            };
            use windows_sys::Win32::UI::WindowsAndMessaging::{
                CreateWindowExW, DestroyIcon, DispatchMessageW, GetMessageW, RegisterClassW,
                RegisterWindowMessageW, TranslateMessage, MSG, WNDCLASSW,
            };

            let hinst = GetModuleHandleW(std::ptr::null());
            let class_name: Vec<u16> = "AetherTrayHostClass\0".encode_utf16().collect();
            let wc = WNDCLASSW {
                style: 0,
                lpfnWndProc: Some(tray_wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinst,
                hIcon: std::ptr::null_mut(),
                hCursor: std::ptr::null_mut(),
                hbrBackground: std::ptr::null_mut(),
                lpszMenuName: std::ptr::null(),
                lpszClassName: class_name.as_ptr(),
            };
            let _ = RegisterClassW(&wc);

            let taskbar_msg_name: Vec<u16> = "TaskbarCreated\0".encode_utf16().collect();
            let taskbar_created_msg = RegisterWindowMessageW(taskbar_msg_name.as_ptr());

            let ctx = Box::into_raw(Box::new(TrayContext {
                proxy,
                ui_state: Arc::clone(&ui_state),
                taskbar_created_msg,
                nid: std::mem::zeroed(),
            }));
            let title: Vec<u16> = "AETHER Tray\0".encode_utf16().collect();
            let hwnd = CreateWindowExW(
                0,
                class_name.as_ptr(),
                title.as_ptr(),
                0,
                0,
                0,
                0,
                0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                hinst,
                ctx as *const core::ffi::c_void,
            );
            if hwnd.is_null() {
                drop(Box::from_raw(ctx));
                return;
            }
            ui_state.tray_hwnd.store(hwnd as isize, Ordering::Relaxed);

            let hicon = create_orb_hicon_32x32();
            let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
            nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = hwnd;
            nid.uID = 1;
            nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
            nid.uCallbackMessage = WM_TRAY_CALLBACK;
            nid.hIcon = hicon;
            let tip_utf16: Vec<u16> = "AETHER — Star Citizen AI Co-Pilot\0"
                .encode_utf16()
                .collect();
            let copy_len = tip_utf16.len().min(nid.szTip.len());
            nid.szTip[..copy_len].copy_from_slice(&tip_utf16[..copy_len]);
            (*ctx).nid = nid;

            if Shell_NotifyIconW(NIM_ADD, &nid) != 0 {
                ui_state.tray_active.store(true, Ordering::Relaxed);
            }

            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
            ui_state.tray_hwnd.store(0, Ordering::Relaxed);
            ui_state.tray_active.store(false, Ordering::Relaxed);
            if !hicon.is_null() {
                let _ = DestroyIcon(hicon);
            }
        })
        .ok();
}

#[cfg(windows)]
pub fn run_native_desktop(
    port: u16,
    event_loop: tao::event_loop::EventLoop<DesktopCommand>,
    ui_state: Arc<DesktopUiState>,
) {
    use tao::dpi::{LogicalPosition, LogicalSize};
    use tao::event::{Event, WindowEvent};
    use tao::event_loop::ControlFlow;
    use tao::window::{Icon, Window, WindowBuilder};
    use wry::{WebContext, WebView, WebViewBuilder};

    let main_url = format!("http://127.0.0.1:{port}/");
    let overlay_url = format!("http://127.0.0.1:{port}/?overlay=1");
    let icon = Icon::from_rgba(synthesize_orb_rgba_32x32(), 32, 32).ok();
    let wv_data_dir = crate::config::resolve_data_dir().join("webview2");
    let _ = std::fs::create_dir_all(&wv_data_dir);
    let mut web_context = WebContext::new(Some(wv_data_dir));

    spawn_tray_icon_thread(event_loop.create_proxy(), Arc::clone(&ui_state));

    let main_win = match WindowBuilder::new()
        .with_title("AETHER — Star Citizen AI Co-Pilot")
        .with_inner_size(LogicalSize::new(1280.0, 840.0))
        .with_min_inner_size(LogicalSize::new(980.0, 680.0))
        .with_window_icon(icon.clone())
        .build(&event_loop)
    {
        Ok(w) => w,
        Err(_) => {
            ui_state.close_tray_window();
            launch_browser_app_fallback(&main_url);
            return;
        }
    };

    let _main_wv = match WebViewBuilder::new_with_web_context(&mut web_context)
        .with_background_color((1, 5, 7, 255))
        .with_url(&main_url)
        .build(&main_win)
    {
        Ok(wv) => wv,
        Err(_) => {
            drop(main_win);
            ui_state.close_tray_window();
            launch_browser_app_fallback(&main_url);
            return;
        }
    };

    let main_id = main_win.id();
    let mut overlay_win: Option<Window> = None;
    let mut _overlay_wv: Option<WebView> = None;

    event_loop.run(move |event, elwt, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                window_id,
                ..
            } if window_id == main_id => {
                if ui_state.minimize_to_tray.load(Ordering::Relaxed)
                    && ui_state.tray_active.load(Ordering::Relaxed)
                {
                    main_win.set_visible(false);
                    ui_state.apply_state_command(&DesktopCommand::HideToTray);
                } else {
                    ui_state.apply_state_command(&DesktopCommand::Quit);
                    ui_state.close_tray_window();
                    *control_flow = ControlFlow::Exit;
                }
            }
            Event::UserEvent(cmd) => {
                ui_state.apply_state_command(&cmd);
                match cmd {
                    DesktopCommand::ShowMainWindow => {
                        main_win.set_minimized(false);
                        main_win.set_visible(true);
                        main_win.set_focus();
                    }
                    DesktopCommand::HideToTray => {
                        main_win.set_visible(false);
                    }
                    DesktopCommand::ToggleMainWindow => {
                        let visible = ui_state.main_visible.load(Ordering::Relaxed);
                        if visible {
                            main_win.set_minimized(false);
                        }
                        main_win.set_visible(visible);
                        if visible {
                            main_win.set_focus();
                        }
                    }
                    DesktopCommand::SetMinimizeToTray(_) => {}
                    DesktopCommand::Quit => {
                        ui_state.close_tray_window();
                        *control_flow = ControlFlow::Exit;
                    }
                    DesktopCommand::SetOverlayVisible(visible) => {
                        if visible {
                            if overlay_win.is_none() {
                                let screen_w = main_win
                                    .primary_monitor()
                                    .or_else(|| main_win.current_monitor())
                                    .map(|m| m.size().width as f64 / m.scale_factor().max(1.0))
                                    .unwrap_or(1920.0);
                                let ow = 430.0;
                                let oh = 260.0;
                                if let Ok(owin) = WindowBuilder::new()
                                    .with_title("AETHER HUD Overlay")
                                    .with_decorations(false)
                                    .with_transparent(true)
                                    .with_always_on_top(true)
                                    .with_focused(false)
                                    .with_inner_size(LogicalSize::new(ow, oh))
                                    .with_position(LogicalPosition::new(
                                        (screen_w - ow - 16.0).max(20.0),
                                        16.0,
                                    ))
                                    .build(elwt)
                                {
                                    apply_clickthrough_overlay_styles(&owin);
                                    if let Ok(owv) =
                                        WebViewBuilder::new_with_web_context(&mut web_context)
                                            .with_transparent(true)
                                            .with_background_color((0, 0, 0, 0))
                                            .with_url(&overlay_url)
                                            .build(&owin)
                                    {
                                        _overlay_wv = Some(owv);
                                        overlay_win = Some(owin);
                                    }
                                }
                            }
                            if let Some(ref w) = overlay_win {
                                w.set_visible(true);
                                apply_clickthrough_overlay_styles(w);
                            }
                        } else if let Some(ref w) = overlay_win {
                            w.set_visible(false);
                        }
                    }
                }
            }
            _ => {
                let _ = &_overlay_wv;
            }
        }
    });
}

#[cfg(not(windows))]
pub fn run_native_desktop(_port: u16, _event_loop: (), _ui_state: Arc<DesktopUiState>) {}
