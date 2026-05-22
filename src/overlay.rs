use egui::{ViewportBuilder, ViewportId, Color32, Pos2, Rect, CornerRadius, pos2};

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

#[derive(Debug, Clone, Copy)]
pub struct MonitorBounds {
    pub rect: egui::Rect,
    pub scale_factor: f32,
}

/// Native monitor resolution and cursor tracking without AppHandle or enigo dependencies.
pub fn get_monitor_under_cursor() -> Option<MonitorBounds> {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
        use windows::Win32::Graphics::Gdi::{MonitorFromPoint, GetMonitorInfoW, MONITORINFO, MONITOR_DEFAULTTONEAREST};
        use windows::Win32::Foundation::POINT;

        unsafe {
            let mut pt = POINT::default();
            if GetCursorPos(&mut pt).is_ok() {
                let h_monitor = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
                if !h_monitor.is_invalid() {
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
            if let Some(screens) = NSScreen::screens() {
                for screen in screens.iter() {
                    let frame = screen.frame();
                    if pt.x >= frame.origin.x 
                        && pt.x < (frame.origin.x + frame.size.width)
                        && pt.y >= frame.origin.y
                        && pt.y < (frame.origin.y + frame.size.height) 
                    {
                        // Convert Cocoa coordinates (bottom-left origin) to standard desktop coordinates (top-left origin)
                        if let Some(primary_screen) = screens.first() {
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
        }
    }

    None
}

#[cfg(target_os = "windows")]
pub fn force_overlay_topmost() {
    use windows::core::PCWSTR;
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowW, SetWindowPos, HWND_TOPMOST,
        SWP_NOMOVE, SWP_NOSIZE, SWP_NOACTIVATE, SWP_SHOWWINDOW
    };

    unsafe {
        let title: Vec<u16> = "HandyRecordingOverlayViewport\0".encode_utf16().collect();
        if let Ok(hwnd) = FindWindowW(None, PCWSTR(title.as_ptr())) {
            if !hwnd.is_invalid() {
                let _ = SetWindowPos(
                    hwnd,
                    Some(HWND_TOPMOST),
                    0, 0, 0, 0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            }
        }
    }
}

pub struct RecordingOverlay {
    pub state: OverlayState,
    pub mic_levels: Vec<f32>,
    pub fade_alpha: f32,
    pub target_alpha: f32,
}

impl Default for RecordingOverlay {
    fn default() -> Self {
        Self::new()
    }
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
                    .frame(egui::Frame::NONE)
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
        let (rect, _scale) = match bounds {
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
                // Return 0.0, but show() screens this case beforehand
                0.0
            }
        };

        Pos2::new(x, y)
    }

    fn render(&self, ui: &mut egui::Ui) {
        let rect = ui.max_rect();
        let bg_color = Color32::from_rgba_premultiplied(20, 20, 20, (self.fade_alpha * 220.0) as u8);

        ui.painter().rect_filled(rect, CornerRadius::same(18), bg_color);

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
        let (response, painter) = ui.allocate_painter(
            egui::vec2(80.0, 20.0),
            egui::Sense::hover(),
        );
        let rect = response.rect;

        // Draw microphone level waveform bars
        let bar_count = if self.mic_levels.is_empty() { 16 } else { self.mic_levels.len().min(16) };
        let bar_width = rect.width() / bar_count as f32;

        for i in 0..bar_count {
            let level = if self.mic_levels.is_empty() { 0.05 } else { self.mic_levels.get(i).copied().unwrap_or(0.0) };
            let bar_h = (level * rect.height()).max(2.0);
            let x = rect.left() + i as f32 * bar_width + bar_width * 0.15;
            let bar_rect = egui::Rect::from_min_size(
                egui::pos2(x, rect.center().y - bar_h / 2.0),
                egui::vec2(bar_width * 0.7, bar_h),
            );
            painter.rect_filled(
                bar_rect,
                egui::CornerRadius::same(2),

                egui::Color32::from_rgba_premultiplied(99, 179, 237, (self.fade_alpha * 255.0) as u8),
            );
        }

        ui.ctx().request_repaint_after(std::time::Duration::from_millis(16));
    }

    fn render_spinner(&self, ui: &mut egui::Ui, label: &str) {
        ui.add(egui::Spinner::new().size(16.0));
        ui.add_space(6.0);
        ui.colored_label(Color32::from_rgba_premultiplied(255, 255, 255, (self.fade_alpha * 255.0) as u8), label);
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(16));
    }
}
