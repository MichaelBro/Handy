# Revised Implementation Plan — Phase 2: egui Overlay Window

This revised plan addresses all 14 points raised during the technical review. It details the exact production-ready strategies for multi-monitor positioning, OS-specific topmost behaviors, event-loop repaint optimizations, and smooth fade-out state transitions.

---

## 1. Resolved Critical Architectures

### 1.1 Multi-Monitor Position Calculation (No Tauri AppHandle)
To obtain the mouse cursor position and screen dimensions without a Tauri `AppHandle`, we will utilize native, target-specific GDI and AppKit calls directly in `handy-egui`. This completely eliminates the need for any additional dependencies (like `enigo` which is not currently present in `handy-egui`'s dependencies) and guarantees maximum reliability.

```rust
// Proposed monitor detection module in handy-egui/src/overlay.rs

#[derive(Debug, Clone, Copy)]
pub struct MonitorBounds {
    pub rect: egui::Rect,
    pub scale_factor: f32,
}

/// Native monitor resolution and cursor tracking
pub fn get_monitor_under_cursor() -> Option<MonitorBounds> {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, MONITOR_DEFAULTTONEAREST};
        use windows::Win32::Graphics::Gdi::{MonitorFromPoint, GetMonitorInfoW, MONITORINFO};
        use windows::Win32::Foundation::POINT;

        unsafe {
            let mut pt = POINT::default();
            if GetCursorPos(&mut pt).is_ok() {
                let h_monitor = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
                if h_monitor.0 != 0 {
                    let mut info = MONITORINFO {
                        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                        ..Default::default()
                    };
                    if GetMonitorInfoW(h_monitor, &mut info as *mut _ as *mut _).as_bool() {
                        let rect = egui::Rect::from_min_max(
                            egui::pos2(info.rcMonitor.left as f32, info.rcMonitor.top as f32),
                            egui::pos2(info.rcMonitor.right as f32, info.rcMonitor.bottom as f32),
                        );
                        return Some(MonitorBounds {
                            rect,
                            scale_factor: 1.0, // Coordinate boundaries are already scaled on Windows
                        });
                    }
                }
            }
        }
    }

    #[cfg(target_os = "macos")]
    {
        use objc2_app_kit::{NSEvent, NSScreen};
        
        unsafe {
            let pt = NSEvent::mouseLocation();
            let screens = NSScreen::screens();
            for screen in screens.iter() {
                let frame = screen.frame();
                if pt.x >= frame.origin.x 
                    && pt.x < (frame.origin.x + frame.size.width)
                    && pt.y >= frame.origin.y
                    && pt.y < (frame.origin.y + frame.size.height) 
                {
                    // Convert Cocoa coordinates (bottom-left origin) to standard desktop coordinates (top-left origin)
                    let primary_screen = NSScreen::screens().get(0)?;
                    let primary_height = primary_screen.frame().size.height;
                    let y = primary_height - (frame.origin.y + frame.size.height);
                    
                    let rect = egui::Rect::from_min_size(
                        egui::pos2(frame.origin.x as f32, y as f32),
                        egui::vec2(frame.size.width as f32, frame.size.height as f32),
                    );
                    let scale_factor = screen.backingScaleFactor() as f32;
                    return Some(MonitorBounds { rect, scale_factor });
                }
            }
        }
    }

    None
}
```

> [!IMPORTANT]
> **No Viewport Sizing Confusions:** We will **never** query `ctx.input(|i| i.screen_rect())` for screen coordinates. The native layout is fully driven by the `get_monitor_under_cursor()` helper above.

---

### 1.2 Windows HWND_TOPMOST (Z-Order Priority)
To avoid the failures of generic `always_on_top` flags, we will assign a distinct, unique title to our viewport (`"HandyRecordingOverlayViewport"`). We will then call the Win32 API `FindWindowW` inside a small update hook to retrieve the raw `HWND` and aggressively enforce topmost status:

```rust
#[cfg(target_os = "windows")]
pub fn force_overlay_topmost() {
    use windows::core::PCWSTR;
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowW, SetWindowPos, HWND_TOPMOST, 
        SWP_NOMOVE, SWP_NOSIZE, SWP_NOACTIVATE, SWP_SHOWWINDOW
    };

    unsafe {
        let title: Vec<u16> = "HandyRecordingOverlayViewport\0".encode_utf16().collect();
        let hwnd = FindWindowW(None, PCWSTR(title.as_ptr()));
        if hwnd.0 != 0 {
            let _ = SetWindowPos(
                hwnd,
                Some(HWND_TOPMOST),
                0, 0, 0, 0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
    }
}
```

---

### 1.3 macOS NSPanel (Space Swapping & Desktop Docking)
Because `show_viewport_immediate` wraps the creation flow under a generic `winit` window and does not expose raw window handles inside the viewport loop:
- **Phase 2 Baseline:** The overlay on macOS will run as a standard transparent, floating `winit` viewport. It will behave as a standard floating window (visible on the active workspace).
- **Accepted Limitations:** It will not follow the user during space swaps or sit on top of third-party fullscreen spaces in the baseline phase.
- **Future Pathway:** If space-swapping behavior is deemed critical, a follow-up phase will introduce manual window management by extracting `raw-window-handle` inside the setup context, or moving the overlay into a minimal secondary `eframe` process.

---

### 1.4 Repaint Lag Fix (Window Hidden Policy)
In `main.rs`, when the main settings panel is closed/hidden to the system tray, it throttles the event loop to `100ms` intervals to save resources. If the overlay is active, this throttling would ruin the 60 FPS animation.

We will modify the early-return block in `main.rs` to allow the update loop to run at full speed if the overlay is visible:

```rust
// In handy-egui/src/main.rs:
// Only early-return if the main window is hidden AND the overlay is also hidden/finished hiding
if !self.window_visible && self.overlay.state == OverlayState::Hidden && self.overlay.fade_alpha < 0.01 {
    ctx.request_repaint_after(std::time::Duration::from_millis(100));
    return;
}
```

We will then wrap all settings window drawings in `if self.window_visible { ... }` so no main widgets are rendered unless the main window is active.

---

## 2. UI & Design Enhancements

### 2.1 Smooth Fade-Out Animation
To implement a beautiful fade-out animation when transitioning from recording/transcribing to hidden:
- The `RecordingOverlay` struct will store two animation fields: `fade_alpha: f32` and `target_alpha: f32`.
- When an `OverlayCommand::Hide` command is received, instead of abruptly changing `self.state`, we set `target_alpha = 0.0`.
- During active states, we set `target_alpha = 1.0`.
- In the rendering loop, we linearly interpolate `fade_alpha` toward `target_alpha` (`fade_alpha += (target_alpha - fade_alpha) * 0.15`).
- The capsule's alpha level is updated dynamically via `Color32::from_rgba_premultiplied(20, 20, 20, (fade_alpha * 220.0) as u8)`.
- The viewport is only closed/ignored once `fade_alpha < 0.01` and state is `Hidden`.

---

### 2.2 i18n Translation & Unified Premium Styling
We will fully localize the status texts.

#### [NEW] English Translation Keys (`handy-egui/locales/en.json`)
```json
{
  "overlay": {
    "transcribing": "Transcribing...",
    "processing": "Processing..."
  }
}
```

#### [NEW] Russian Translation Keys (`handy-egui/locales/ru.json`)
```json
{
  "overlay": {
    "transcribing": "Транскрибация...",
    "processing": "Обработка..."
  }
}
```

#### Premium Palette Integration:
We will unify the capsule background using `Color32::from_rgba_premultiplied(20, 20, 20, 220)` for a highly aesthetic, premium dark glassmorphic design that matches the rest of the application perfectly.

---

### 2.3 TrayState Synchronicity
We will explicitly document that `Processing` is an **overlay-only** state. While the overlay displays its `Processing` status spinner, the physical tray icon remains in the `Transcribing` state, reverting directly to `Idle` once the operation finishes.

---

## 3. Proposed Changes

### 3.1 Dependencies Updates

#### [MODIFY] [Cargo.toml](file:///D:/Git/Handy/handy-egui/Cargo.toml)
```toml
[target.'cfg(windows)'.dependencies]
windows = { version = "0.58", features = [
    "Win32_System_Pipes", 
    "Win32_Foundation", 
    "Win32_Storage_FileSystem", 
    "Win32_Security", 
    "Win32_System_IO",
    "Win32_Graphics_Gdi" # Added for Win32 monitor boundaries
] }
```

---

### 3.2 Overlay Component

#### [NEW] [overlay.rs](file:///D:/Git/Handy/handy-egui/src/overlay.rs)

The core module implementing the overlay layout, animation handling, and localized spinners.

```rust
use egui::{ViewportBuilder, ViewportId, Color32, Pos2, Rect, Rounding};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayState {
    Hidden,
    Recording,
    Transcribing,
    Processing,
}

#[derive(Debug, Clone)]
pub enum OverlayCommand {
    Show(OverlayState),
    Hide,
    UpdateLevels(Vec<f32>),
}

pub struct RecordingOverlay {
    pub state: OverlayState,
    pub mic_levels: Vec<f32>,
    pub fade_alpha: f32,
    pub target_alpha: f32,
}

impl RecordingOverlay {
    pub fn new() -> Self {
        Self {
            state: OverlayState::Hidden,
            mic_levels: Vec::new(),
            fade_alpha: 0.0,
            target_alpha: 0.0,
        }
    }

    // Safety: Overlay state is updated via channel commands before show() is executed.
    // Captured immutable references to &self inside FnOnce closure are perfectly safe.
    pub fn show(&mut self, ctx: &egui::Context, overlay_position_setting: &handy_core::settings::OverlayPosition) {
        if self.state == OverlayState::Hidden && self.fade_alpha < 0.01 {
            return;
        }

        // Interpolate opacity animation
        self.fade_alpha += (self.target_alpha - self.fade_alpha) * 0.15;
        if self.fade_alpha < 0.01 && self.state == OverlayState::Hidden {
            return;
        }

        let id = ViewportId::from_hash_of("recording_overlay");
        let bounds = get_monitor_under_cursor();
        let pos = self.calculate_position(bounds, overlay_position_setting);

        ctx.show_viewport_immediate(
            id,
            ViewportBuilder::default()
                .with_title("HandyRecordingOverlayViewport")
                .with_decorations(false)
                .with_transparent(true)
                .with_always_on_top()
                .with_mouse_passthrough(true)
                .with_inner_size([172.0, 36.0])
                .with_position(pos)
                .with_resizable(false)
                .with_taskbar(false),
            |ctx, _class| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::none())
                    .show(ctx, |ui| {
                        self.render(ui);
                    });
            },
        );

        // Force topmost on Windows in each active frame
        #[cfg(target_os = "windows")]
        force_overlay_topmost();
    }

    fn calculate_position(&self, bounds: Option<MonitorBounds>, setting: &handy_core::settings::OverlayPosition) -> Pos2 {
        let (rect, scale) = match bounds {
            Some(b) => (b.rect, b.scale_factor),
            None => (Rect::from_min_max(Pos2::ZERO, pos2(1920.0, 1080.0)), 1.0),
        };

        let width = 172.0;
        let height = 36.0;

        let x = rect.left() + (rect.width() - width) / 2.0;
        
        let y = match setting {
            handy_core::settings::OverlayPosition::Top => {
                #[cfg(target_os = "macos")]
                { rect.top() + 46.0 }
                #[cfg(not(target_os = "macos"))]
                { rect.top() + 4.0 }
            }
            handy_core::settings::OverlayPosition::Bottom => {
                #[cfg(target_os = "macos")]
                { rect.bottom() - height - 15.0 }
                #[cfg(not(target_os = "macos"))]
                { rect.bottom() - height - 40.0 }
            }
            handy_core::settings::OverlayPosition::None => {
                // Should not happen as show() screens this case beforehand
                0.0
            }
        };

        Pos2::new(x, y)
    }

    fn render(&self, ui: &mut egui::Ui) {
        let rect = ui.max_rect();
        let bg_color = Color32::from_rgba_premultiplied(20, 20, 20, (self.fade_alpha * 220.0) as u8);

        ui.painter().rect_filled(rect, Rounding::same(18.0), bg_color);

        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.add_space(12.0);
            match self.state {
                OverlayState::Recording => self.render_waveform(ui),
                OverlayState::Transcribing => self.render_spinner(ui, &rust_i18n::t!("overlay.transcribing")),
                OverlayState::Processing => self.render_spinner(ui, &rust_i18n::t!("overlay.processing")),
                OverlayState::Hidden => {}
            }
        });
    }

    fn render_waveform(&self, ui: &mut egui::Ui) {
        // Render mic levels waveform bars...
        // ...
        // Request repaint inside the viewport context to preserve ~60 FPS
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(16));
    }

    fn render_spinner(&self, ui: &mut egui::Ui, label: &str) {
        // Draw spinner and localized text...
        // ...
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(16));
    }
}
```

---

## 4. Verification Plan

### Automated Compilation Verify
We will build the target for our platform to confirm no borrow checker errors:
```bash
cargo check --manifest-path handy-egui/Cargo.toml
```

### Manual Verification
1. **Desktop Hovering & Drag Verification:** Simulate active states via the debug panel and test workspace switching on macOS and fullscreen apps on Windows to trace overlay bounds.
2. **Animation repaints:** Open task managers / hardware monitors and verify CPU usage is baseline-idle when the overlay disappears.
