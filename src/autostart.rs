use auto_launch::AutoLaunchBuilder;
use std::env;
use tracing::{error, info};

/// Configure autostart registration using auto-launch.
/// Pass --start-hidden flag when launching automatically.
pub fn set_autostart(enabled: bool) {
    let current_exe = match env::current_exe() {
        Ok(path) => path,
        Err(e) => {
            error!("Failed to get current executable path for autostart: {}", e);
            return;
        }
    };

    let path_str = current_exe.to_str().unwrap_or_default();
    let auto = AutoLaunchBuilder::new()
        .set_app_name("Handy")
        .set_app_path(path_str)
        .set_args(&["--start-hidden"])
        .build();

    match auto {
        Ok(auto) => {
            if enabled {
                if !auto.is_enabled().unwrap_or(false) {
                    if let Err(e) = auto.enable() {
                        error!("Failed to enable autostart: {}", e);
                    } else {
                        info!("Autostart successfully enabled with --start-hidden");
                    }
                }
            } else {
                if auto.is_enabled().unwrap_or(false) {
                    if let Err(e) = auto.disable() {
                        error!("Failed to disable autostart: {}", e);
                    } else {
                        info!("Autostart successfully disabled");
                    }
                }
            }
        }
        Err(e) => {
            error!("Failed to build AutoLaunch settings: {}", e);
        }
    }
}
