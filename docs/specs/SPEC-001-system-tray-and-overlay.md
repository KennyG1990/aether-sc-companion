# SPEC-001: Win32 System Tray & Click-Through Transparent HUD Overlay

- **Component:** Desktop Windowing Shell (`backend-rs/src/desktop.rs`, `backend-rs/src/main.rs`, `backend-rs/src/config.rs`, `frontend/src/components/InspectorPanel.tsx`)
- **Problem Statement:** Pilots flying Star Citizen fullscreen or borderless-fullscreen want AETHER running quietly out of their Alt-Tab switcher, with instant Show/Hide access, overlay toggling, and clean lifecycle teardown when closing the window.
- **Prior Baseline:** Click-through `430×260` transparent overlay (`WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE`) existed in `desktop.rs`, triggered via `/api/overlay/toggle` and `toggle_hud_overlay`; **System Tray was missing**.

## 1. Architecture & Win32 Implementation
- **Native System Tray Thread (`spawn_tray_icon_thread`):** Uses `windows-sys` (`Win32_UI_Shell`, `Win32_UI_WindowsAndMessaging`) to register a hidden message-only tray host window and call `Shell_NotifyIconW` (`NIM_ADD` / `NIM_DELETE`) using `synthesize_orb_rgba_32x32()`-derived icon resources.
- **Native Context Menu (`TrackPopupMenu`):** Right-click or double-click on the tray icon provides:
  1. `Show / Hide AETHER Deck` -> sends `DesktopCommand::ToggleMainWindow`
  2. `Toggle Click-Through HUD Overlay` -> sends `DesktopCommand::SetOverlayVisible(!current)`
  3. `Quit AETHER` -> removes tray icon (`NIM_DELETE`) and exits the `tao` event loop (`ControlFlow::Exit`)
- **Minimize-to-Tray Behavior:** Configurable via `AetherConfig.minimize_to_tray` (`false` by default for backwards compatibility). When `true`, `WindowEvent::CloseRequested` hides `main_win` instead of shutting down the backend.

## 2. API & Settings Contract
- **Config Key (`AetherConfig`):** `minimize_to_tray: bool` (`#[serde(default)]`).
- **Endpoints:**
  - `GET /api/desktop/tray` -> `{supported: true, tray_active, main_visible, minimize_to_tray, overlay_visible}`
  - `POST /api/desktop/tray` -> accepts `{action: "show" | "hide" | "toggle" | "set_minimize_to_tray", minimize_to_tray?: bool}` and dispatches `DesktopCommand` across `desktop_proxy` + updates state safely in headless or GUI mode.

## 3. Security & Rollback
- **EAC Safety:** Zero hooks or DLL injection into game processes. Overlay uses standard DWM layered window attributes (`WS_EX_NOACTIVATE | WS_EX_TRANSPARENT`).
- **Rollback:** Setting `minimize_to_tray = false` restores immediate quit-on-close behavior.

## 4. Verification Requirements
1. Unit test (`test_v010_tray_and_overlay_state_transitions`) validating `ShowMainWindow`, `HideToTray`, `ToggleMainWindow`, `SetOverlayVisible`, and `Quit` state transitions + config serialization.
2. Live headless/server check confirming `GET /api/desktop/tray` and `POST /api/desktop/tray` update state cleanly without crashing when `desktop_proxy` is absent.
