#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

pub mod autostart;
pub mod dock;
pub mod i18n;
pub mod ipc;
pub mod logging;
pub mod settings_store;
pub mod tray;
pub mod overlay;
pub mod app;
pub mod managers;
pub mod ui;
pub mod onboarding;
pub mod actions;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub mod apple_intelligence;
pub mod audio_feedback;
pub mod audio_toolkit;
pub mod cli;
pub mod clipboard;
pub mod context;
pub mod events;
pub mod helpers;
pub mod input;
pub mod llm_client;
pub mod portable;
pub mod shortcut;
pub mod signal_handle;
pub mod transcription_coordinator;
pub mod utils;


// Configure rust-i18n with locales directory at crate root
rust_i18n::i18n!("locales", fallback = "en");

use std::sync::{Arc, Mutex};
use tracing::info;

// ── Font Fallbacks ─────────────────────────────────────────────────
pub fn load_fallback_fonts(fonts: &mut egui::FontDefinitions) {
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
        "Handy",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_inner_size([740.0, 720.0])
                .with_min_inner_size([680.0, 570.0])
                .with_visible(!start_hidden),
            ..Default::default()
        },
        Box::new(move |cc| {

            let (event_tx, event_rx) = std::sync::mpsc::channel();
            let app_settings = std::sync::Arc::new(std::sync::Mutex::new(settings.clone()));
            
            // Note: in a real app, enigo needs to be initialized. We just use a placeholder here for compilation.
            let enigo = std::sync::Arc::new(std::sync::Mutex::new(enigo::Enigo::new(&enigo::Settings::default()).unwrap()));
            
            let audio_mgr = crate::managers::audio::AudioRecordingManager::new(
                app_settings.clone(),
                event_tx.clone(),
            ).unwrap();
            
            let model_mgr = std::sync::Arc::new(crate::managers::model::ModelManager::new(
                app_settings.clone(),
                event_tx.clone(),
            ).unwrap());
            
            let history_mgr = std::sync::Arc::new(crate::managers::history::HistoryManager::new(
                app_settings.clone(),
                event_tx.clone(),
            ).unwrap());
            
            let transcription_mgr = crate::managers::transcription::TranscriptionManager::new(
                app_settings.clone(),
                event_tx.clone(),
                model_mgr.clone(),
                audio_mgr.clone(),
            ).unwrap();
            
            // Coordinator needs full context, but context needs coordinator... wait.
            // Coordinator takes HandyContext.
            // We can construct the context with a dummy coordinator then replace it, or use Arc::new_cyclic
            
            let ctx = crate::context::HandyContext {
                audio_manager: audio_mgr.clone(),
                transcription_manager: transcription_mgr.clone(),
                history_manager: history_mgr.clone(),
                event_tx: event_tx.clone(),
                enigo,
                settings: app_settings.clone(),
                // Use a dummy coordinator initially, then update it. Wait, TranscriptionCoordinator doesn't implement Default.
                coordinator: std::sync::Arc::new(crate::transcription_coordinator::TranscriptionCoordinator { tx: std::sync::mpsc::channel().0 }),
            };
            
            // Re-create the actual coordinator with the context
            let coordinator = std::sync::Arc::new(crate::transcription_coordinator::TranscriptionCoordinator::new(ctx.clone()));
            
            let mut final_ctx = ctx.clone();
            final_ctx.coordinator = coordinator.clone();
            
            // Init shortcuts
            crate::shortcut::init_shortcuts(&final_ctx);

            let app = app::HandyApp::new(
                cc,
                settings,
                tray_manager,
                start_hidden,
                ipc_log,
                final_ctx,
                audio_mgr,
                model_mgr,
                history_mgr,
                event_rx,
            );
            Ok(Box::new(app))
        }),
    ).map_err(|e| e.to_string())?;

    Ok(())
}
