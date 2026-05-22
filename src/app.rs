use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::sync::mpsc::{Sender, Receiver};
use handy_core::settings::AppSettings;
use crate::overlay::{RecordingOverlay, OverlayCommand, OverlayState};
use crate::tray::{AppTray, TrayState, TrayTheme};
use crate::ui::{Section, sidebar, footer};
use crate::managers::audio::AudioRecordingManager;
use crate::managers::model::ModelManager;
use crate::managers::history::HistoryManager;
use crate::context::HandyContext;

use crate::ipc;

pub struct HandyApp {
    pub settings:       AppSettings,
    pub active_section: Section,

    // Managers (stubs in Phase 3, real in Phase 5)
    pub audio_mgr:   Arc<AudioRecordingManager>,
    pub model_mgr:   Arc<ModelManager>,
    pub history_mgr: Arc<HistoryManager>,

    // Overlay (Phase 2)
    pub overlay:    RecordingOverlay,
    pub overlay_tx: Sender<OverlayCommand>,
    pub overlay_rx: Receiver<OverlayCommand>,

    // Tray (Phase 1)
    pub tray:       AppTray,
    pub tray_state: TrayState,
    pub tray_theme: TrayTheme,

    // Async model download
    pub download_state: DownloadState,
    pub ctx: HandyContext,
    pub event_rx: Receiver<crate::events::AppEvent>,

    // UI-only state
    pub window_visible:     bool,
    pub ipc_log:            Arc<Mutex<Vec<String>>>,
    pub shortcut_recording: HashMap<String, bool>,
    pub available_update:   Option<String>,
    pub onboarding_step:    crate::onboarding::OnboardingStep,
}

pub struct DownloadState {
    pub promise:          Option<poll_promise::Promise<Result<(), String>>>,
    pub progress:         f32,
    pub rx:               Option<Receiver<f32>>,
    pub downloading_id:   Option<String>,
}

impl HandyApp {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        settings: AppSettings,
        tray: AppTray,
        start_hidden: bool,
        ipc_log: Arc<Mutex<Vec<String>>>,
        ctx: HandyContext,
        audio_mgr: Arc<AudioRecordingManager>,
        model_mgr: Arc<ModelManager>,
        history_mgr: Arc<HistoryManager>,
        event_rx: Receiver<crate::events::AppEvent>,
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

        crate::load_fallback_fonts(&mut fonts);
        cc.egui_ctx.set_fonts(fonts);

        // Start with dark theme
        cc.egui_ctx.set_visuals(egui::Visuals::dark());

        let (overlay_tx, overlay_rx) = std::sync::mpsc::channel();
        let overlay = RecordingOverlay::new();

        let mut app = Self {
            settings,
            active_section: Section::General,
            audio_mgr,
            model_mgr,
            history_mgr,
            overlay,
            overlay_tx,
            overlay_rx,
            tray,
            tray_state: TrayState::Idle,
            tray_theme: TrayTheme::Light,
            ctx,
            download_state: DownloadState {
                promise: None,
                progress: 0.0,
                rx: None,
                downloading_id: None,
            },
            event_rx,
            window_visible: !start_hidden,
            ipc_log,
            shortcut_recording: HashMap::new(),
            available_update: None,
            onboarding_step: crate::onboarding::OnboardingStep::Checking,
        };

        // Advance checking phase to actual state right away
        app.advance_onboarding();

        // If starting hidden, configure the initial tray state, unless onboarding prevents it
        if start_hidden {
            if app.onboarding_step != crate::onboarding::OnboardingStep::Done {
                app.window_visible = true; // force window open if onboarding required
            } else {
                app.tray.update_state(app.tray_state, app.tray_theme);
            }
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

    fn poll_events(&mut self, ctx: &egui::Context) {
        // ── Non-blocking IPC Polling ────────────────────────────────
        if let Some(forwarded_args) = ipc::try_recv() {
            tracing::info!("Received remote command via IPC: {:?}", forwarded_args);
            if let Ok(mut logs) = self.ipc_log.lock() {
                logs.push(format!("Forwarded: {:?}", forwarded_args));
            }

            // Handle individual commands
            if forwarded_args.toggle_transcription {
                self.tray_state = match self.tray_state {
                    TrayState::Idle => {
                        let _ = self.overlay_tx.send(OverlayCommand::Show(OverlayState::Recording));
                        TrayState::Recording
                    }
                    _ => {
                        let _ = self.overlay_tx.send(OverlayCommand::Hide);
                        TrayState::Idle
                    }
                };
                self.tray.update_state(self.tray_state, self.tray_theme);
            }
            if forwarded_args.toggle_post_process {
                self.tray_state = match self.tray_state {
                    TrayState::Idle => {
                        let _ = self.overlay_tx.send(OverlayCommand::Show(OverlayState::Transcribing));
                        TrayState::Transcribing
                    }
                    _ => {
                        let _ = self.overlay_tx.send(OverlayCommand::Hide);
                        TrayState::Idle
                    }
                };
                self.tray.update_state(self.tray_state, self.tray_theme);
            }
            if forwarded_args.cancel {
                let _ = self.overlay_tx.send(OverlayCommand::Hide);
                self.tray_state = TrayState::Idle;
                self.tray.update_state(self.tray_state, self.tray_theme);
            }
            if forwarded_args.debug {
                self.settings.debug_mode = true;
                let _ = crate::settings_store::save_settings(&self.settings);
            }
            // Show window if start_hidden was NOT requested explicitly
            if !forwarded_args.start_hidden {
                self.window_visible = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                crate::dock::set_dock_icon_visible(true);
            }
        }

        // ── Non-blocking Tray Menu Event Polling ──────────────────────
        if let Ok(event) = muda::MenuEvent::receiver().try_recv() {
            tracing::debug!("Received tray menu click event: {:?}", event);
            if event.id == self.tray.item_settings.id() {
                self.window_visible = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                crate::dock::set_dock_icon_visible(true);
            } else if event.id == self.tray.item_copy.id() {
                if let Ok(Some(entry)) = self.history_mgr.get_latest_completed_entry() {
                    ctx.copy_text(entry.transcription_text.clone());
                }
                tracing::info!("Copied last transcript to clipboard.");
            } else if event.id == self.tray.item_unload.id() {
                let _ = self.ctx.transcription_manager.unload_model();
                tracing::info!("Model unload requested.");
            } else if event.id == self.tray.item_cancel.id() {
                let _ = self.overlay_tx.send(OverlayCommand::Hide);
                self.tray_state = TrayState::Idle;
                self.tray.update_state(self.tray_state, self.tray_theme);
                tracing::info!("Recording cancelled via tray.");
            } else if event.id == self.tray.item_quit.id() {
                tracing::info!("Shutdown requested via tray.");
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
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

        // ── Non-blocking AppEvent Polling ────────────────────────────────
        while let Ok(event) = self.event_rx.try_recv() {
            match event {
                crate::events::AppEvent::UpdateLevels(levels) => {
                    let _ = self.overlay_tx.send(OverlayCommand::UpdateLevels(levels));
                }
                crate::events::AppEvent::SetOverlayState(state) => {
                    let _ = self.overlay_tx.send(OverlayCommand::Show(state));
                }
                crate::events::AppEvent::SetTrayState(state) => {
                    self.tray_state = state;
                    self.tray.update_state(self.tray_state, self.tray_theme);
                }
                crate::events::AppEvent::DownloadProgress { model_id, progress } => {
                    self.download_state.progress = progress;
                    self.download_state.downloading_id = Some(model_id);
                }
                crate::events::AppEvent::ModelStateEvent(state_evt) => {
                    if state_evt.event_type == "download-complete" {
                        self.download_state.promise = None;
                        self.download_state.rx = None;
                        self.download_state.downloading_id = None;
                        self.download_state.progress = 0.0;
                    }
                }
                crate::events::AppEvent::CancelOperation => {
                    let _ = self.overlay_tx.send(OverlayCommand::Hide);
                    self.tray_state = TrayState::Idle;
                    self.tray.update_state(self.tray_state, self.tray_theme);
                }
                _ => {}
            }
        }

        if let Some(promise) = &self.download_state.promise {
            if promise.ready().is_some() {
                self.download_state.promise = None;
                self.download_state.rx = None;
                self.download_state.downloading_id = None;
                self.download_state.progress = 0.0;
            }
        }
    }

    pub fn advance_onboarding(&mut self) {
        self.onboarding_step = match self.onboarding_step {
            crate::onboarding::OnboardingStep::Checking => {
                crate::onboarding::check_onboarding_status(&*self.model_mgr)
            }
            crate::onboarding::OnboardingStep::Permissions => {
                let models = self.model_mgr.get_available_models();
                if models.iter().any(|m| m.is_downloaded) {
                    crate::onboarding::OnboardingStep::Done
                } else {
                    crate::onboarding::OnboardingStep::ModelSelect
                }
            }
            crate::onboarding::OnboardingStep::ModelSelect => crate::onboarding::OnboardingStep::Done,
            crate::onboarding::OnboardingStep::Done => crate::onboarding::OnboardingStep::Done,
        };

        if self.onboarding_step == crate::onboarding::OnboardingStep::Done {
            self.initialize_after_onboarding();
        }
    }

    fn initialize_after_onboarding(&mut self) {
        self.tray.update_state(self.tray_state, self.tray_theme);
        let _ = crate::audio_toolkit::list_input_devices();
        let _ = crate::audio_toolkit::list_output_devices();
    }
}

impl eframe::App for HandyApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Poll IPC, Tray, and download events
        self.poll_events(ctx);

        // Close to tray policy
        if ctx.input(|i| i.viewport().close_requested()) && self.settings.show_tray_icon {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.window_visible = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            crate::dock::set_dock_icon_visible(false);
            tracing::info!("Window hidden to tray instead of quitting.");
        }

        // Throttle drawing if window is hidden and overlay is idle/hidden
        if !self.window_visible && self.overlay.state == OverlayState::Hidden && self.overlay.fade_alpha < 0.01 {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
            return;
        }

        // Draw main settings window UI if visible
        if self.window_visible {
            self.apply_custom_style(ctx);

            if self.onboarding_step != crate::onboarding::OnboardingStep::Done {
                // Force reveal if hidden
                if ctx.input(|i| i.viewport().close_requested()) {
                    // Let them close to tray, but if they click the tray again it will show onboarding
                }
                
                egui::CentralPanel::default().show(ctx, |ui| {
                    crate::onboarding::render_onboarding(self, ui, ctx);
                });
            } else {
                // SidePanel (Sidebar)
                egui::SidePanel::left("sidebar_panel")
                    .exact_width(170.0)
                    .resizable(false)
                    .show(ctx, |ui| {
                        sidebar::render_sidebar(ui, &mut self.active_section);
                    });

                // TopBottomPanel (Footer)
                egui::TopBottomPanel::bottom("footer_panel")
                    .exact_height(32.0)
                    .show(ctx, |ui| {
                        footer::render_footer(ui);
                    });

                // CentralPanel for section contents
                egui::CentralPanel::default().show(ctx, |ui| {
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            crate::ui::sections::render_section(ui, self);
                        });
                });
            }
        }

        // Draw recording overlay if active
        if self.settings.overlay_position != handy_core::settings::OverlayPosition::None {
            self.overlay.show(ctx, &self.settings.overlay_position);
        }



        // Repaint at ~60fps while interactive or overlay fades
        ctx.request_repaint_after(std::time::Duration::from_millis(16));
    }
}
