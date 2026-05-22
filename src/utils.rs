use crate::context::HandyContext;
use log::info;
use crate::shortcut;

// Re-export all utility modules for easy access
// pub use crate::audio_feedback::*;
pub use crate::clipboard::*;
pub use crate::overlay::*;
pub use crate::tray::*;

/// Centralized cancellation function that can be called from anywhere in the app.
/// Handles cancelling both recording and transcription operations and updates UI state.
pub fn cancel_current_operation(ctx: &HandyContext) {
    info!("Initiating operation cancellation...");

    // Unregister the cancel shortcut asynchronously
    shortcut::unregister_cancel_shortcut(ctx);

    // Cancel any ongoing recording
    let recording_was_active = ctx.audio_manager.is_recording();
    ctx.audio_manager.cancel_recording();

    // Update tray icon and hide overlay
    let _ = ctx.event_tx.send(crate::events::AppEvent::SetTrayState(crate::tray::TrayState::Idle));
    let _ = ctx.event_tx.send(crate::events::AppEvent::SetOverlayState(crate::overlay::OverlayState::Hidden));

    // Unload model if immediate unload is enabled
    ctx.transcription_manager.maybe_unload_immediately("cancellation");

    // Notify coordinator so it can keep lifecycle state coherent.
    ctx.coordinator.notify_cancel(recording_was_active);

    info!("Operation cancellation completed - returned to idle state");
}

/// Check if using the Wayland display server protocol
#[cfg(target_os = "linux")]
pub fn is_wayland() -> bool {
    std::env::var("WAYLAND_DISPLAY").is_ok()
        || std::env::var("XDG_SESSION_TYPE")
            .map(|v| v.to_lowercase() == "wayland")
            .unwrap_or(false)
}

/// Check if running on KDE Plasma desktop environment
#[cfg(target_os = "linux")]
pub fn is_kde_plasma() -> bool {
    std::env::var("XDG_CURRENT_DESKTOP")
        .map(|v| v.to_uppercase().contains("KDE"))
        .unwrap_or(false)
        || std::env::var("KDE_SESSION_VERSION").is_ok()
}

/// Check if running on KDE Plasma with Wayland
#[cfg(target_os = "linux")]
pub fn is_kde_wayland() -> bool {
    is_wayland() && is_kde_plasma()
}

use std::path::PathBuf;

pub fn get_app_data_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
            return Some(std::path::Path::new(&local_app_data).join("Handy"));
        }
    }
    dirs::data_dir().map(|p| p.join("Handy"))
}

pub fn get_resources_dir() -> PathBuf {
    std::env::current_exe()
        .map(|p| p.parent().unwrap().join("resources"))
        .unwrap_or_else(|_| PathBuf::from("resources"))
}
