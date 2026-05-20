#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

pub mod autostart;
pub mod dock;
pub mod i18n;
pub mod ipc;
pub mod logging;
pub mod settings_store;
pub mod tray;
pub mod overlay;

// Configure rust-i18n with locales directory at crate root
rust_i18n::i18n!("locales", fallback = "en");

use handy_core::settings::AppSettings;
use overlay::{RecordingOverlay, OverlayState, OverlayCommand};
use std::sync::{Arc, Mutex};
use tracing::{debug, info};

// ── Font Fallbacks ─────────────────────────────────────────────────
fn load_fallback_fonts(fonts: &mut egui::FontDefinitions) {
    use font_kit::family_name::FamilyName;
    use font_kit::properties::Properties;
    use font_kit::source::SystemSource;

    let source = SystemSource::new();
    let prop = Properties::new();

    let fallbacks = [
        // Emoji
        (
            "emoji_fallback",
            &[
                FamilyName::Title("Segoe UI Emoji".into()),
                FamilyName::Title("Apple Color Emoji".into()),
                FamilyName::Title("Noto Color Emoji".into()),
            ][..],
        ),
        // Japanese
        (
            "cjk_fallback",
            &[
                FamilyName::Title("Meiryo".into()),
                FamilyName::Title("Yu Gothic".into()),
                FamilyName::Title("Hiragino Sans".into()),
                FamilyName::Title("Noto Sans CJK JP".into()),
            ][..],
        ),
        // Arabic
        (
            "arabic_fallback",
            &[
                FamilyName::Title("Segoe UI".into()),
                FamilyName::Title("Geeza Pro".into()),
                FamilyName::Title("Noto Sans Arabic".into()),
            ][..],
        ),
    ];

    for (name, families) in fallbacks {
        if let Ok(handle) = source.select_best_match(families, &prop) {
            match handle {
                font_kit::handle::Handle::Path { path, font_index } => {
                    if let Ok(bytes) = std::fs::read(path) {
                        let mut font_data = egui::FontData::from_owned(bytes);
                        font_data.index = font_index;
                        fonts
                            .font_data
                            .insert(name.to_owned(), std::sync::Arc::new(font_data));
                        fonts
                            .families
                            .entry(egui::FontFamily::Proportional)
                            .or_default()
                            .push(name.to_owned());
                    }
                }
                font_kit::handle::Handle::Memory { bytes, font_index } => {
                    let mut font_data = egui::FontData::from_owned((*bytes).clone());
                    font_data.index = font_index;
                    fonts
                        .font_data
                        .insert(name.to_owned(), std::sync::Arc::new(font_data));
                    fonts
                        .families
                        .entry(egui::FontFamily::Proportional)
                        .or_default()
                        .push(name.to_owned());
                }
            }
        }
    }
}

// ── App State ──────────────────────────────────────────────────────
struct ProtoApp {
    settings: AppSettings,
    tray: tray::AppTray,
    tray_state: tray::TrayState,
    tray_theme: tray::TrayTheme,
    window_visible: bool,
    last_transcript: String,
    fps_history: Vec<f64>,
    last_frame: std::time::Instant,
    show_debug_panel: bool,
    ipc_log: Arc<Mutex<Vec<String>>>,
    overlay: RecordingOverlay,
    overlay_tx: std::sync::mpsc::Sender<OverlayCommand>,
    overlay_rx: std::sync::mpsc::Receiver<OverlayCommand>,
    simulate_audio: bool,
}

impl ProtoApp {
    fn new(
        cc: &eframe::CreationContext<'_>,
        settings: AppSettings,
        tray: tray::AppTray,
        start_hidden: bool,
        ipc_log: Arc<Mutex<Vec<String>>>,
    ) -> Self {
        // Load Inter font
        let mut fonts = egui::FontDefinitions::default();
        fonts.font_data.insert(
            "Inter".to_owned(),
            egui::FontData::from_static(include_bytes!("../resources/Inter-Regular.ttf")).into(),
        );
        fonts
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .insert(0, "Inter".to_owned());

        load_fallback_fonts(&mut fonts);
        cc.egui_ctx.set_fonts(fonts);

        // Start with dark theme
        cc.egui_ctx.set_visuals(egui::Visuals::dark());

        let (overlay_tx, overlay_rx) = std::sync::mpsc::channel();
        let overlay = RecordingOverlay::new();

        let mut app = Self {
            settings,
            tray,
            tray_state: tray::TrayState::Idle,
            tray_theme: tray::TrayTheme::Light,
            window_visible: !start_hidden,
            last_transcript: "Initial transcript output for testing clipboard copy action."
                .to_string(),
            fps_history: Vec::with_capacity(120),
            last_frame: std::time::Instant::now(),
            show_debug_panel: false,
            ipc_log,
            overlay,
            overlay_tx,
            overlay_rx,
            simulate_audio: false,
        };

        // If starting hidden, configure the initial tray state
        if start_hidden {
            app.tray.update_state(app.tray_state, app.tray_theme);
        }

        app
    }

    fn apply_custom_style(&self, ctx: &egui::Context) {
        let mut style = (*ctx.style()).clone();
        style.visuals.window_fill = egui::Color32::from_rgb(18, 18, 18);
        style.visuals.panel_fill = egui::Color32::from_rgb(24, 24, 24);
        style.visuals.widgets.noninteractive.bg_fill = egui::Color32::from_rgb(32, 32, 32);
        style.visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(40, 40, 40);
        style.visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(55, 55, 55);
        style.visuals.widgets.active.bg_fill = egui::Color32::from_rgb(70, 70, 70);
        style.visuals.selection.bg_fill = egui::Color32::from_rgb(45, 85, 160);

        style.visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(6);
        style.visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(6);
        style.visuals.widgets.active.corner_radius = egui::CornerRadius::same(6);
        style.visuals.widgets.noninteractive.corner_radius = egui::CornerRadius::same(6);
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(12.0, 6.0);
        style.visuals.window_corner_radius = egui::CornerRadius::same(10);
        ctx.set_style(style);
    }
}

impl eframe::App for ProtoApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // ── Non-blocking IPC Polling ────────────────────────────────
        if let Some(forwarded_args) = ipc::try_recv() {
            info!("Received remote command via IPC: {:?}", forwarded_args);
            if let Ok(mut logs) = self.ipc_log.lock() {
                logs.push(format!("Forwarded: {:?}", forwarded_args));
            }

            // Handle individual commands
            if forwarded_args.toggle_transcription {
                self.tray_state = match self.tray_state {
                    tray::TrayState::Idle => {
                        let _ = self.overlay_tx.send(OverlayCommand::Show(OverlayState::Recording));
                        tray::TrayState::Recording
                    }
                    _ => {
                        let _ = self.overlay_tx.send(OverlayCommand::Hide);
                        tray::TrayState::Idle
                    }
                };
                self.tray.update_state(self.tray_state, self.tray_theme);
            }
            if forwarded_args.toggle_post_process {
                self.tray_state = match self.tray_state {
                    tray::TrayState::Idle => {
                        let _ = self.overlay_tx.send(OverlayCommand::Show(OverlayState::Transcribing));
                        tray::TrayState::Transcribing
                    }
                    _ => {
                        let _ = self.overlay_tx.send(OverlayCommand::Hide);
                        tray::TrayState::Idle
                    }
                };
                self.tray.update_state(self.tray_state, self.tray_theme);
            }
            if forwarded_args.cancel {
                let _ = self.overlay_tx.send(OverlayCommand::Hide);
                self.tray_state = tray::TrayState::Idle;
                self.tray.update_state(self.tray_state, self.tray_theme);
            }
            if forwarded_args.debug {
                self.settings.debug_mode = true;
                let _ = settings_store::save_settings(&self.settings);
            }
            // Show window if start_hidden was NOT requested explicitly
            if !forwarded_args.start_hidden {
                self.window_visible = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                dock::set_dock_icon_visible(true);
            }
        }

        // ── Non-blocking Tray Menu Event Polling ──────────────────────
        if let Ok(event) = muda::MenuEvent::receiver().try_recv() {
            debug!("Received tray menu click event: {:?}", event);
            if event.id == self.tray.item_settings.id() {
                self.window_visible = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                dock::set_dock_icon_visible(true);
            } else if event.id == self.tray.item_copy.id() {
                ctx.copy_text(self.last_transcript.clone());
                info!("Copied last transcript to clipboard.");
            } else if event.id == self.tray.item_unload.id() {
                info!("Model unload requested.");
            } else if event.id == self.tray.item_cancel.id() {
                let _ = self.overlay_tx.send(OverlayCommand::Hide);
                self.tray_state = tray::TrayState::Idle;
                self.tray.update_state(self.tray_state, self.tray_theme);
                info!("Recording cancelled via tray.");
            } else if event.id == self.tray.item_quit.id() {
                info!("Shutdown requested via tray.");
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }

        // ── Intercept Close/Hide to Tray Policy ──────────────────────
        if ctx.input(|i| i.viewport().close_requested()) && self.settings.show_tray_icon {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.window_visible = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            dock::set_dock_icon_visible(false);
            info!("Window hidden to tray instead of quitting.");
        }

        // ── Non-blocking Overlay Command Polling ──────────────────────
        while let Ok(cmd) = self.overlay_rx.try_recv() {
            match cmd {
                OverlayCommand::Show(state) => {
                    self.overlay.state = state;
                    self.overlay.target_alpha = 1.0;
                }
                OverlayCommand::Hide => {
                    self.overlay.state = OverlayState::Hidden;
                    self.overlay.target_alpha = 0.0;
                }
                OverlayCommand::UpdateLevels(levels) => {
                    self.overlay.mic_levels = levels;
                }
            }
        }

        // Only early-return and throttle if the main window is hidden AND the overlay is also hidden/finished hiding
        if !self.window_visible && self.overlay.state == OverlayState::Hidden && self.overlay.fade_alpha < 0.01 {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
            return;
        }

        // FPS tracking
        let now = std::time::Instant::now();
        let dt = now.duration_since(self.last_frame).as_secs_f64();
        self.last_frame = now;
        let fps = if dt > 0.0 { 1.0 / dt } else { 0.0 };
        self.fps_history.push(fps);
        if self.fps_history.len() > 120 {
            self.fps_history.remove(0);
        }
        let avg_fps: f64 = if self.fps_history.is_empty() {
            0.0
        } else {
            self.fps_history.iter().sum::<f64>() / self.fps_history.len() as f64
        };

        if self.window_visible {
            self.apply_custom_style(ctx);

            // ── Top Bar ────────────────────────────────────────────────
        egui::TopBottomPanel::top("top_bar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Handy — Egui Infrastructure Migration Prototype");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Hide Window 📋").clicked() {
                        self.window_visible = false;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                        dock::set_dock_icon_visible(false);
                    }
                    ui.label(format!("FPS: {avg_fps:.0}"));
                });
            });
        });

        // ── Main UI Panel ──────────────────────────────────────────
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                // ── Section 1: Settings Store Editor & Verification ──
                ui.group(|ui| {
                    ui.label(
                        egui::RichText::new("1. Settings Store & autostart")
                            .size(16.0)
                            .strong(),
                    );
                    ui.separator();

                    let mut settings_changed = false;

                    // Start Hidden toggle
                    if ui
                        .checkbox(&mut self.settings.start_hidden, "Launch Start Hidden")
                        .changed()
                    {
                        settings_changed = true;
                    }

                    // Autostart toggle
                    if ui
                        .checkbox(
                            &mut self.settings.autostart_enabled,
                            "Enable Launch on Startup",
                        )
                        .changed()
                    {
                        autostart::set_autostart(self.settings.autostart_enabled);
                        settings_changed = true;
                    }

                    // Sound feedback toggle
                    if ui
                        .checkbox(&mut self.settings.audio_feedback, "Sound Feedback Enabled")
                        .changed()
                    {
                        settings_changed = true;
                    }

                    // Volume slider
                    ui.horizontal(|ui| {
                        ui.label("Feedback Sound Volume:");
                        if ui
                            .add(egui::Slider::new(
                                &mut self.settings.audio_feedback_volume,
                                0.0..=1.0,
                            ))
                            .changed()
                        {
                            settings_changed = true;
                        }
                    });

                    // Settings save path
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new(format!(
                            "Settings location: {:?}",
                            settings_store::get_settings_path()
                        ))
                        .size(12.0)
                        .weak(),
                    );

                    if settings_changed {
                        if let Err(e) = settings_store::save_settings(&self.settings) {
                            tracing::error!("Failed to save settings: {}", e);
                        }
                    }
                });

                ui.add_space(12.0);

                // ── Section 2: Tray Icon & Theme State ──────────────
                ui.group(|ui| {
                    ui.label(
                        egui::RichText::new("2. System Tray & muda Dynamic Menu")
                            .size(16.0)
                            .strong(),
                    );
                    ui.separator();

                    ui.horizontal(|ui| {
                        ui.label("Simulate Tray State:");
                        if ui
                            .radio_value(&mut self.tray_state, tray::TrayState::Idle, "Idle")
                            .clicked()
                        {
                            self.tray.update_state(self.tray_state, self.tray_theme);
                        }
                        if ui
                            .radio_value(
                                &mut self.tray_state,
                                tray::TrayState::Recording,
                                "Recording",
                            )
                            .clicked()
                        {
                            self.tray.update_state(self.tray_state, self.tray_theme);
                        }
                        if ui
                            .radio_value(
                                &mut self.tray_state,
                                tray::TrayState::Transcribing,
                                "Transcribing",
                            )
                            .clicked()
                        {
                            self.tray.update_state(self.tray_state, self.tray_theme);
                        }
                    });

                    ui.horizontal(|ui| {
                        ui.label("Simulate Tray Theme:");
                        if ui
                            .radio_value(
                                &mut self.tray_theme,
                                tray::TrayTheme::Light,
                                "Light (Default)",
                            )
                            .clicked()
                        {
                            self.tray.update_state(self.tray_state, self.tray_theme);
                        }
                        if ui
                            .radio_value(&mut self.tray_theme, tray::TrayTheme::Dark, "Dark")
                            .clicked()
                        {
                            self.tray.update_state(self.tray_state, self.tray_theme);
                        }
                        if ui
                            .radio_value(&mut self.tray_theme, tray::TrayTheme::Colored, "Colored")
                            .clicked()
                        {
                            self.tray.update_state(self.tray_state, self.tray_theme);
                        }
                    });

                    ui.label(
                        egui::RichText::new(
                            "Right-click the Handy tray icon to verify dynamic menu actions.",
                        )
                        .size(13.0)
                        .weak(),
                    );
                });
                ui.add_space(12.0);

                // ── Section 2.5: Recording Overlay Simulation ────────
                ui.group(|ui| {
                    ui.label(
                        egui::RichText::new("2.5. Recording Overlay Simulation")
                            .size(16.0)
                            .strong(),
                    );
                    ui.separator();

                    ui.horizontal(|ui| {
                        ui.label("Trigger State:");
                        if ui.button("Hide").clicked() {
                            let _ = self.overlay_tx.send(OverlayCommand::Hide);
                        }
                        if ui.button("Recording").clicked() {
                            let _ = self.overlay_tx.send(OverlayCommand::Show(OverlayState::Recording));
                        }
                        if ui.button("Transcribing").clicked() {
                            let _ = self.overlay_tx.send(OverlayCommand::Show(OverlayState::Transcribing));
                        }
                        if ui.button("Processing").clicked() {
                            let _ = self.overlay_tx.send(OverlayCommand::Show(OverlayState::Processing));
                        }
                    });

                    ui.horizontal(|ui| {
                        ui.checkbox(&mut self.simulate_audio, "Simulate Audio Levels (16 bars Waveform)");
                    });

                    ui.horizontal(|ui| {
                        ui.label("Overlay Position:");
                        let mut pos_changed = false;
                        if ui
                            .radio_value(
                                &mut self.settings.overlay_position,
                                handy_core::settings::OverlayPosition::None,
                                "None",
                            )
                            .changed()
                        {
                            pos_changed = true;
                        }
                        if ui
                            .radio_value(
                                &mut self.settings.overlay_position,
                                handy_core::settings::OverlayPosition::Top,
                                "Top",
                            )
                            .changed()
                        {
                            pos_changed = true;
                        }
                        if ui
                            .radio_value(
                                &mut self.settings.overlay_position,
                                handy_core::settings::OverlayPosition::Bottom,
                                "Bottom",
                            )
                            .changed()
                        {
                            pos_changed = true;
                        }

                        if pos_changed {
                            if let Err(e) = settings_store::save_settings(&self.settings) {
                                tracing::error!("Failed to save settings: {}", e);
                            }
                        }
                    });
                });

                ui.add_space(12.0);

                // ── Section 3: Font & Localized i18n ─────────────────
                ui.group(|ui| {
                    ui.label(
                        egui::RichText::new("3. rust-i18n Localization")
                            .size(16.0)
                            .strong(),
                    );
                    ui.separator();

                    ui.label(format!(
                        "Current language setting: {}",
                        self.settings.app_language
                    ));
                    ui.horizontal(|ui| {
                        ui.label("Change app language:");
                        if ui.button("English").clicked() {
                            self.settings.app_language = "en".to_string();
                            i18n::init_i18n("en");
                            let _ = settings_store::save_settings(&self.settings);
                        }
                        if ui.button("Русский").clicked() {
                            self.settings.app_language = "ru".to_string();
                            i18n::init_i18n("ru");
                            let _ = settings_store::save_settings(&self.settings);
                        }
                        if ui.button("Deutsch").clicked() {
                            self.settings.app_language = "de".to_string();
                            i18n::init_i18n("de");
                            let _ = settings_store::save_settings(&self.settings);
                        }
                    });

                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label("Localized strings:");
                        ui.colored_label(
                            egui::Color32::LIGHT_GREEN,
                            format!("tray.settings: \"{}\"", rust_i18n::t!("tray.settings")),
                        );
                        ui.colored_label(
                            egui::Color32::LIGHT_GREEN,
                            format!(
                                "accessibility.openSettings: \"{}\"",
                                rust_i18n::t!("accessibility.openSettings")
                            ),
                        );
                    });
                });

                ui.add_space(12.0);

                // ── Section 4: Single-Instance IPC & Logs Verification ──
                ui.group(|ui| {
                    ui.label(
                        egui::RichText::new("4. Single-Instance IPC Logs")
                            .size(16.0)
                            .strong(),
                    );
                    ui.separator();

                    ui.checkbox(&mut self.show_debug_panel, "Show IPC Message Stream");

                    if self.show_debug_panel {
                        ui.label("Start a second process from terminal to trigger forwarding:");
                        ui.colored_label(
                            egui::Color32::LIGHT_BLUE,
                            "cargo run --bin handy-egui -- --toggle-transcription",
                        );

                        if let Ok(logs) = self.ipc_log.lock() {
                            if logs.is_empty() {
                                ui.label("(no IPC events logged yet)");
                            } else {
                                for log in logs.iter().rev().take(5) {
                                    ui.label(format!("• {log}"));
                                }
                            }
                        }
                    }
                });

                ui.add_space(12.0);

                // ── Section 5: Widget & Multi-script rendering ────────
                ui.group(|ui| {
                    ui.label(
                        egui::RichText::new("5. Font & Multi-script rendering verification")
                            .size(16.0)
                            .strong(),
                    );
                    ui.separator();

                    ui.label("Latin: The quick brown fox jumps over the lazy dog");
                    ui.label(
                        "Cyrillic (Russian): Быстрая бурая лиса перепрыгнула через ленивую собаку",
                    );
                    ui.label("Japanese: 素早い茶色の狐が怠惰な犬を飛び越えた");
                    ui.label("Arabic (RTL): الثعلب البني السريع قفز فوق الكلب الكسول");
                    ui.label("Emoji: 🎤 🎧 ✅ ❌ ⚙️ 🔊 📋 🌍 🚀 💬");
                });

                ui.add_space(20.0);
            });
        });
        }

        if self.settings.overlay_position != handy_core::settings::OverlayPosition::None {
            self.overlay.show(ctx, &self.settings.overlay_position);
        }

        if self.simulate_audio && self.overlay.state == OverlayState::Recording {
            use std::time::SystemTime;
            let time = SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap()
                .as_secs_f64();
            let mut mock_levels = Vec::new();
            for i in 0..16 {
                let val = ((time * 3.0 + i as f64 * 0.5).sin() * 0.4 + 0.5) as f32;
                mock_levels.push(val.max(0.05).min(0.95));
            }
            let _ = self.overlay_tx.send(OverlayCommand::UpdateLevels(mock_levels));
        }

        ctx.request_repaint_after(std::time::Duration::from_millis(16));
    }
}

// ── main ───────────────────────────────────────────────────────────
fn main() -> Result<(), Box<dyn std::error::Error>> {
    run().map_err(|e| e.into())
}

fn run() -> Result<(), String> {
    // 1. Parse command line arguments
    let cli_args = ipc::CliArgs::parse_from_env();

    // 2. Enforce Single-Instance locking and CLI arg forwarding
    let instance = single_instance::SingleInstance::new("com.handy.app.lock").map_err(|e| e.to_string())?;
    if !instance.is_single() {
        if ipc::try_send_to_existing(&cli_args) {
            println!("Forwarded arguments to running instance, exiting.");
        } else {
            eprintln!("Failed to forward arguments to running instance.");
        }
        std::process::exit(0);
    }

    // 3. Load App Settings (with automatic legacy Tauri-store unwrapping migration)
    let mut settings = settings_store::load_settings();

    // Overwrite debug mode if requested via command line
    if cli_args.debug {
        settings.debug_mode = true;
    }

    // 4. Initialize logging using daily rolling tracing appender
    let _log_guard = logging::init_logging(settings.debug_mode);
    info!("Handy Egui application starting...");

    // 5. Initialize i18n
    i18n::init_i18n(&settings.app_language);

    // 6. Sync autostart
    autostart::set_autostart(settings.autostart_enabled);

    // 7. Initialize IPC channels and start background Named Pipe/Unix Socket listener
    ipc::init_ipc_channels();
    ipc::start_listener();

    // Log queue for UI verification
    let ipc_log = Arc::new(Mutex::new(Vec::new()));

    // 8. Initialize dynamic AppTray icon & menu
    let mut tray_manager = tray::AppTray::new();
    if settings.show_tray_icon && !cli_args.no_tray {
        tray_manager.init();
    }

    // Determine initial start-hidden status
    let start_hidden = cli_args.start_hidden || settings.start_hidden;
    info!("App launch configuration: start_hidden={}", start_hidden);

    // Run eframe app native event loop
    eframe::run_native(
        "Handy — egui prototype",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_inner_size([740.0, 720.0])
                .with_min_inner_size([680.0, 570.0])
                .with_visible(!start_hidden),
            ..Default::default()
        },
        Box::new(move |cc| {
            let app = ProtoApp::new(cc, settings, tray_manager, start_hidden, ipc_log);
            Ok(Box::new(app))
        }),
    ).map_err(|e| e.to_string())?;

    Ok(())
}
