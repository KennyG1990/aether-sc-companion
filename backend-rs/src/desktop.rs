//! Native Rust Desktop Shell (`tao` + `wry` Edge WebView2) & 100% EAC-Safe Click-Through Star Citizen HUD Overlay.

use std::net::TcpListener;
use std::process::Command;
type PathBufCandidate = std::path::PathBuf;

#[derive(Debug, Clone)]
pub enum DesktopCommand {
    SetOverlayVisible(bool),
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
pub fn run_native_desktop(port: u16, event_loop: tao::event_loop::EventLoop<DesktopCommand>) {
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

    let main_win = match WindowBuilder::new()
        .with_title("AETHER — Star Citizen AI Co-Pilot")
        .with_inner_size(LogicalSize::new(1280.0, 840.0))
        .with_min_inner_size(LogicalSize::new(980.0, 680.0))
        .with_window_icon(icon.clone())
        .build(&event_loop)
    {
        Ok(w) => w,
        Err(_) => {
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
                *control_flow = ControlFlow::Exit;
            }
            Event::UserEvent(DesktopCommand::SetOverlayVisible(visible)) => {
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
                            .with_position(LogicalPosition::new((screen_w - ow - 16.0).max(20.0), 16.0))
                            .build(elwt)
                        {
                            apply_clickthrough_overlay_styles(&owin);
                            if let Ok(owv) = WebViewBuilder::new_with_web_context(&mut web_context)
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
            _ => {
                let _ = &_overlay_wv;
            }
        }
    });
}

#[cfg(not(windows))]
pub fn run_native_desktop(_port: u16, _event_loop: ()) {}
